use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

pub use super::{
    failure_log_error_store::FailureLogErrorStore, failure_log_path_store::FailureLogPathStore,
    failure_log_retention_store::FailureLogRetentionStore, failure_log_stores::FailureLogStores,
};
use super::{failure_log_state::FailureLogState, step_record::StepRecord};
use crate::{
    application::ports::outbound::DomainEventHandlerPort,
    domain::{
        messages::events::{Event, StepFinishedPayload},
        value_objects::RepositoryName,
    },
};

const FAILURE_LOG_MARKER: &str = "ephact-failure-log-v1\n";

/// Persists complete workflow run diagnostics outside the repository being
/// executed.
///
/// The handler buffers step details until the run completes, but flushes an
/// early run failure immediately so that errors occurring before a summary is
/// available are not lost.
pub struct FailureLogHandler {
    states: Arc<Mutex<HashMap<String, FailureLogState>>>,
    temp_root: PathBuf,
    errors: FailureLogErrorStore,
    retention: FailureLogRetentionStore,
    paths: FailureLogPathStore,
}

impl FailureLogHandler {
    /// Creates a handler writing below the process system temporary directory.
    pub fn new() -> Self {
        Self::with_temp_root(std::env::temp_dir())
    }

    /// Creates a handler writing below `temp_root`.
    pub fn with_temp_root(temp_root: impl Into<PathBuf>) -> Self {
        Self::with_temp_root_and_stores(
            temp_root,
            FailureLogErrorStore::new(),
            FailureLogPathStore::new(),
            FailureLogRetentionStore::new(),
        )
    }

    /// Creates a handler with caller-owned status stores for composition-root wiring.
    pub fn with_temp_root_and_stores(
        temp_root: impl Into<PathBuf>,
        errors: FailureLogErrorStore,
        paths: FailureLogPathStore,
        retention: FailureLogRetentionStore,
    ) -> Self {
        Self {
            states: Arc::new(Mutex::new(HashMap::new())),
            temp_root: temp_root.into(),
            errors,
            paths,
            retention,
        }
    }

    /// Returns the shared error status store used by this handler.
    pub fn error_store(&self) -> FailureLogErrorStore {
        self.errors.clone()
    }

    /// Returns the shared path status store used by this handler.
    pub fn path_store(&self) -> FailureLogPathStore {
        self.paths.clone()
    }

    fn prune_expired_logs(&self, now: SystemTime, retention: Duration) {
        let root = self.temp_root.join("ephact");
        let Ok(repositories) = fs::read_dir(root) else {
            return;
        };
        for repository in repositories.flatten() {
            self.prune_repository_logs(repository, now, retention);
        }
    }

    fn prune_repository_logs(
        &self,
        repository: fs::DirEntry,
        now: SystemTime,
        retention: Duration,
    ) {
        let Ok(repository_type) = repository.file_type() else {
            return;
        };
        if !repository_type.is_dir() {
            return;
        }
        let Ok(logs) = fs::read_dir(repository.path()) else {
            return;
        };
        for log in logs.flatten() {
            self.prune_log(log, now, retention);
        }
    }

    fn prune_log(&self, log: fs::DirEntry, now: SystemTime, retention: Duration) {
        if !Self::is_expired_log(&log, now, retention) {
            return;
        }
        self.remove_expired_log(&log.path());
    }

    fn remove_expired_log(&self, path: &Path) {
        if let Err(error) = fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            self.errors.record(format!(
                "failed to remove expired failure log '{}': {error}",
                path.display()
            ));
        }
    }

    fn is_expired_log(log: &fs::DirEntry, now: SystemTime, retention: Duration) -> bool {
        let Ok(file_type) = log.file_type() else {
            return false;
        };
        if !file_type.is_file() {
            return false;
        }
        let path = log.path();
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        if !file_name.starts_with("failure-") || !file_name.ends_with(".log") {
            return false;
        }
        if !Self::has_ownership_marker(&path) {
            return false;
        }
        let Ok(modified) = log.metadata().and_then(|metadata| metadata.modified()) else {
            return false;
        };
        now.duration_since(modified)
            .map(|age| age > retention)
            .unwrap_or(false)
    }

    fn has_ownership_marker(path: &Path) -> bool {
        let Ok(mut file) = fs::File::open(path) else {
            return false;
        };
        let mut marker = [0; FAILURE_LOG_MARKER.len()];
        file.read_exact(&mut marker).is_ok() && marker.as_slice() == FAILURE_LOG_MARKER.as_bytes()
    }

    fn on_run_started(&self, run_id: &str, repository_path: &str) {
        self.prune_expired_logs(
            SystemTime::now(),
            FailureLogRetentionStore::retention_duration(self.retention.hours()),
        );
        if let Ok(mut states) = self.states.lock() {
            states.insert(
                run_id.to_string(),
                FailureLogState::new(repository_path.to_string()),
            );
        }
    }

    fn on_step_finished(&self, payload: &StepFinishedPayload) {
        let Ok(mut states) = self.states.lock() else {
            return;
        };
        let Some(state) = states.get_mut(payload.run_id()) else {
            return;
        };
        state.record_step(StepRecord::from(payload));
    }

    fn on_run_failed(
        &self,
        run_id: &str,
        repository_path: &str,
        workflow_name: Option<&str>,
        error: &str,
    ) {
        let state = if let Ok(mut states) = self.states.lock() {
            let mut state = states
                .remove(run_id)
                .unwrap_or_else(|| FailureLogState::new(repository_path.to_string()));
            state.ensure_repository_path(repository_path);
            state.record_early_failure(workflow_name.map(str::to_string), error.to_string());
            state
        } else {
            return;
        };
        self.flush(run_id, state, false);
    }

    fn on_run_completed(&self, run_id: &str, repository_path: &str, success: bool) {
        let state = self
            .states
            .lock()
            .ok()
            .and_then(|mut states| states.remove(run_id));
        let Some(state) = state else {
            return;
        };
        let mut state = state;
        state.ensure_repository_path(repository_path);
        self.flush(run_id, state, success);
    }

    fn flush(&self, run_id: &str, state: FailureLogState, success: bool) {
        match self.write_log(run_id, &state, success) {
            Ok(path) => self.paths.record(run_id, path),
            Err(error) => self.errors.record(error),
        }
    }

    fn write_log(
        &self,
        run_id: &str,
        state: &FailureLogState,
        success: bool,
    ) -> Result<PathBuf, String> {
        let (repository_path, _, _) = state.records();
        let repository_name = Self::repository_name(repository_path)?;
        let run_component = Self::safe_filename(run_id);
        let directory = self.temp_root.join("ephact").join(repository_name.as_str());
        let path = directory.join(format!("failure-{run_component}.log"));
        if directory.starts_with(Path::new(repository_path)) {
            return Err(format!(
                "refusing to write failure log '{}' under repository '{}'",
                path.display(),
                repository_path
            ));
        }
        fs::create_dir_all(&directory).map_err(|error| {
            format!(
                "failed to create failure log directory '{}': {error}",
                directory.display()
            )
        })?;
        fs::write(&path, Self::render_log(run_id, state, success)).map_err(|error| {
            format!("failed to write failure log '{}': {error}", path.display())
        })?;
        Ok(path)
    }
    fn repository_name(repository_path: &str) -> Result<RepositoryName, String> {
        let path = Path::new(repository_path);
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string();
        RepositoryName::new(name).map_err(|error| {
            format!(
                "failed to derive failure log repository name from '{}': {error:?}",
                path.display()
            )
        })
    }

    fn safe_filename(run_id: &str) -> String {
        let sanitized: String = run_id
            .chars()
            .map(|character| match character {
                '/' | '\\' => '_',
                _ => character,
            })
            .collect();
        if sanitized.is_empty() {
            "unknown-run".to_string()
        } else {
            sanitized
        }
    }

    fn append_captured_stream(output: &mut String, label: &str, name: &str, captured: &str) {
        output.push_str(label);
        output.push_str(captured);
        if !captured.ends_with('\n') {
            output.push('\n');
        }
        output.push_str(&format!("--- end {name} ---\n"));
    }

    fn render_log(run_id: &str, state: &FailureLogState, success: bool) -> String {
        let outcome = if success { "success" } else { "failure" };
        let (repository_path, steps, early_errors) = state.records();
        let mut output = format!(
            "{FAILURE_LOG_MARKER}Repository: {repository_path}\nRun ID: {run_id}\nOutcome: {outcome}\n",
        );
        for step in steps {
            let (workflow_name, job_id, step_name) = step.identity();
            let (step_success, exit_code) = step.outcome();
            let (stdout, stderr) = step.output();
            let status = if step_success { "succeeded" } else { "failed" };
            output.push_str("\nStep\n");
            output.push_str(&format!("Workflow: {workflow_name}\n"));
            output.push_str(&format!("Job: {job_id}\n"));
            output.push_str(&format!("Step: {step_name}\n"));
            output.push_str(&format!("Status: {status}\n"));
            output.push_str(&format!(
                "Exit code: {}\n",
                exit_code.map_or_else(|| "none".to_string(), |code| code.to_string())
            ));
            Self::append_captured_stream(&mut output, "stdout:\n", "stdout", stdout);
            Self::append_captured_stream(&mut output, "stderr:\n", "stderr", stderr);
        }
        for failure in early_errors {
            output.push_str("\nEarly error\n");
            if let Some(workflow_name) = failure.workflow_name() {
                output.push_str(&format!("Workflow: {workflow_name}\n"));
            }
            output.push_str(&format!("Error: {}\n", failure.error()));
        }
        if !success {
            output.push_str(
                "\nTroubleshooting\n\
Inspect the failed step output and verify its referenced inputs, secrets, and runner environment.\n",
            );
        }
        output
    }
}

impl Default for FailureLogHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl DomainEventHandlerPort for FailureLogHandler {
    fn handle(&self, event: &Event) {
        match event {
            Event::RunStarted(payload) => {
                self.on_run_started(payload.run_id(), payload.repository_path())
            }
            Event::StepFinished(payload) => self.on_step_finished(payload),
            Event::RunFailed(payload) => self.on_run_failed(
                payload.run_id(),
                payload.repository_path(),
                payload.workflow_name(),
                payload.error(),
            ),
            Event::WorkflowRunCompleted(payload) => self.on_run_completed(
                payload.run_id(),
                payload.repository_path(),
                payload.success(),
            ),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::messages::events::{
        RunFailedPayload, RunStartedPayload, StepFinishedDetails, WorkflowRunCompletedPayload,
    };

    fn started(run_id: &str, repository_path: &str) -> Event {
        Event::RunStarted(RunStartedPayload::new(
            run_id.to_string(),
            repository_path.to_string(),
        ))
    }

    fn finished(run_id: &str) -> Event {
        Event::StepFinished(StepFinishedPayload::new(
            run_id.to_string(),
            StepFinishedDetails::new(
                "Build".to_string(),
                "build".to_string(),
                "compile".to_string(),
                false,
                Some(1),
            )
            .with_stdout("stdout details".to_string())
            .with_stderr("stderr details".to_string()),
        ))
    }

    fn successful_finished(run_id: &str) -> Event {
        Event::StepFinished(StepFinishedPayload::new(
            run_id.to_string(),
            StepFinishedDetails::new(
                "Build".to_string(),
                "build".to_string(),
                "compile".to_string(),
                true,
                Some(0),
            )
            .with_stdout("successful stdout".to_string()),
        ))
    }

    #[test]
    fn failed_step_flushes_details_outside_repository() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-1", "/repo/project"));
        handler.handle(&finished("run-1"));
        handler.handle(&Event::WorkflowRunCompleted(
            WorkflowRunCompletedPayload::new(
                "run-1".to_string(),
                "/repo/project".to_string(),
                Vec::new(),
                false,
            ),
        ));

        let path = handler.path_store().take("run-1").unwrap();
        assert!(!path.starts_with("/repo/project"));
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("Outcome: failure"));
        assert!(content.contains("Status: failed"));
        assert!(content.contains("stdout details"));
        assert!(content.contains("stderr details"));
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("failure-run-1.log")
        );
    }

    #[test]
    fn generated_expired_log_is_pruned() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-generated", "/repo/project"));
        handler.handle(&finished("run-generated"));
        handler.handle(&Event::WorkflowRunCompleted(
            WorkflowRunCompletedPayload::new(
                "run-generated".to_string(),
                "/repo/project".to_string(),
                Vec::new(),
                false,
            ),
        ));

        let generated_log = handler.path_store().take("run-generated").unwrap();
        assert!(
            fs::read_to_string(&generated_log)
                .unwrap()
                .starts_with(FAILURE_LOG_MARKER)
        );
        let old = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
        fs::File::open(&generated_log)
            .unwrap()
            .set_modified(old)
            .unwrap();

        handler.handle(&started("trigger-run", "/repo/project"));

        assert!(!generated_log.exists());
    }

    #[test]
    fn expired_unmarked_failure_log_is_not_pruned() {
        let temp_root = tempfile::tempdir().unwrap();
        let log_directory = temp_root.path().join("ephact/project");
        fs::create_dir_all(&log_directory).unwrap();
        let arbitrary_log = log_directory.join("failure-user-created.log");
        fs::write(&arbitrary_log, "user-created").unwrap();
        let old = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
        fs::File::open(&arbitrary_log)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("trigger-run", "/repo/project"));

        assert!(arbitrary_log.exists());
    }

    #[test]
    fn unrelated_expired_log_is_not_pruned() {
        let temp_root = tempfile::tempdir().unwrap();
        let log_directory = temp_root.path().join("ephact/project");
        fs::create_dir_all(&log_directory).unwrap();
        let unrelated_log = log_directory.join("expired.log");
        let owned_log = log_directory.join("failure-run.log");
        fs::write(&unrelated_log, "unrelated").unwrap();
        fs::write(&owned_log, FAILURE_LOG_MARKER).unwrap();
        let old = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
        fs::File::open(&unrelated_log)
            .unwrap()
            .set_modified(old)
            .unwrap();
        fs::File::open(&owned_log)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("trigger-run", "/repo/project"));

        assert!(unrelated_log.exists());
        assert!(!owned_log.exists());
    }

    #[test]
    fn configured_retention_controls_pruning_boundary() {
        let temp_root = tempfile::tempdir().unwrap();
        let log_directory = temp_root.path().join("ephact/project");
        fs::create_dir_all(&log_directory).unwrap();
        let owned_log = log_directory.join("failure-run.log");
        fs::write(&owned_log, FAILURE_LOG_MARKER).unwrap();
        let old = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        fs::File::open(&owned_log)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let retention = FailureLogRetentionStore::new();
        retention.apply_hours(1);
        let handler = FailureLogHandler::with_temp_root_and_stores(
            temp_root.path(),
            FailureLogErrorStore::new(),
            FailureLogPathStore::new(),
            retention,
        );
        handler.handle(&started("trigger-run", "/repo/project"));

        assert!(!owned_log.exists());
    }

    #[test]
    fn missing_expired_owned_log_is_idempotent() {
        let temp_root = tempfile::tempdir().unwrap();
        let log_directory = temp_root.path().join("ephact/project");
        fs::create_dir_all(&log_directory).unwrap();
        let owned_log = log_directory.join("failure-race.log");
        fs::write(&owned_log, "owned").unwrap();
        let old = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
        fs::File::open(&owned_log)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        fs::remove_file(&owned_log).unwrap();
        handler.remove_expired_log(&owned_log);

        assert!(handler.error_store().read_and_clear().is_empty());
    }

    #[test]
    fn retention_duration_converts_hours_without_overflow() {
        assert_eq!(
            FailureLogRetentionStore::retention_duration(2),
            Duration::from_secs(2 * 60 * 60)
        );
        assert_eq!(
            FailureLogRetentionStore::retention_duration(u64::MAX),
            Duration::from_secs(u64::MAX)
        );
    }

    #[test]
    fn retention_store_defaults_to_24_hours_and_shares_updates() {
        let store = FailureLogRetentionStore::new();
        assert_eq!(store.hours(), 24);

        let clone = store.clone();
        clone.apply_hours(72);

        assert_eq!(store.hours(), 72);
    }

    #[test]
    fn early_failure_flushes_immediately() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-2", "/repo/project"));
        handler.handle(&Event::RunFailed(RunFailedPayload::new(
            "run-2".to_string(),
            "/repo/project".to_string(),
            None,
            "workflow could not be read".to_string(),
        )));

        let path = handler.path_store().take("run-2").unwrap();
        assert!(
            fs::read_to_string(path)
                .unwrap()
                .contains("workflow could not be read")
        );
    }

    #[test]
    fn successful_completion_writes_complete_diagnostics() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-3", "/repo/project"));
        handler.handle(&successful_finished("run-3"));
        handler.handle(&Event::WorkflowRunCompleted(
            WorkflowRunCompletedPayload::new(
                "run-3".to_string(),
                "/repo/project".to_string(),
                Vec::new(),
                true,
            ),
        ));

        let path = handler.path_store().take("run-3").unwrap();
        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains("Run ID: run-3"));
        assert!(content.contains("Outcome: success"));
        assert!(content.contains("Status: succeeded"));
        assert!(content.contains("successful stdout"));
    }
    #[test]
    fn failed_log_preserves_stream_bytes_and_troubleshooting_guidance() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-raw", "/repo/project"));
        handler.handle(&Event::StepFinished(StepFinishedPayload::new(
            "run-raw".to_string(),
            StepFinishedDetails::new(
                "Build".to_string(),
                "build".to_string(),
                "compile".to_string(),
                false,
                Some(1),
            )
            .with_stdout("stdout-without-newline".to_string())
            .with_stderr("stderr-without-newline".to_string()),
        )));
        handler.handle(&Event::WorkflowRunCompleted(
            WorkflowRunCompletedPayload::new(
                "run-raw".to_string(),
                "/repo/project".to_string(),
                Vec::new(),
                false,
            ),
        ));

        let path = handler.path_store().take("run-raw").unwrap();
        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains(
            "stdout:\nstdout-without-newline\n--- end stdout ---\n\
             stderr:\nstderr-without-newline\n--- end stderr ---\n"
        ));
        assert!(content.contains(
            "Inspect the failed step output and verify its referenced inputs, secrets, and runner environment."
        ));
        assert!(!content.contains("env:"));
        assert!(!content.contains("command:"));
    }

    #[test]
    fn early_failure_followed_by_completion_writes_only_one_artifact() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-early", "/repo/project"));
        handler.handle(&Event::RunFailed(RunFailedPayload::new(
            "run-early".to_string(),
            "/repo/project".to_string(),
            None,
            "workflow could not be read".to_string(),
        )));

        let path = handler.path_store().take("run-early").unwrap();
        handler.handle(&Event::WorkflowRunCompleted(
            WorkflowRunCompletedPayload::new(
                "run-early".to_string(),
                "/repo/project".to_string(),
                Vec::new(),
                false,
            ),
        ));

        assert!(path.exists());
        assert!(handler.path_store().take("run-early").is_none());
    }

    #[test]
    fn failed_log_retains_successful_steps_before_the_failure() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&started("run-mixed", "/repo/project"));
        handler.handle(&successful_finished("run-mixed"));
        handler.handle(&finished("run-mixed"));
        handler.handle(&Event::WorkflowRunCompleted(
            WorkflowRunCompletedPayload::new(
                "run-mixed".to_string(),
                "/repo/project".to_string(),
                Vec::new(),
                false,
            ),
        ));

        let path = handler.path_store().take("run-mixed").unwrap();
        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains("Status: succeeded"));
        assert!(content.contains("successful stdout"));
        assert!(content.contains("Status: failed"));
        assert!(content.contains("stdout details"));
    }

    #[test]
    fn run_failed_without_started_event_still_writes_diagnostics() {
        let temp_root = tempfile::tempdir().unwrap();
        let handler = FailureLogHandler::with_temp_root(temp_root.path());
        handler.handle(&Event::RunFailed(RunFailedPayload::new(
            "run-no-start".to_string(),
            "/repo/project".to_string(),
            Some("Build".to_string()),
            "workflow could not be read".to_string(),
        )));

        let path = handler.path_store().take("run-no-start").unwrap();
        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains("Workflow: Build"));
        assert!(content.contains("workflow could not be read"));
    }
}
