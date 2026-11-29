mod action_task;
mod run_task;

use std::{path::PathBuf, sync::Arc, time::Duration};

pub use action_task::ActionTask;
use ratatui::{DefaultTerminal, Terminal, backend::CrosstermBackend};
pub use run_task::RunTask;

use super::{
    event_reader::EventReader,
    screen_manager::TuiScreen,
    screens::{ListActionsScreen, ListWorkflowsScreen},
    terminal_guard::TerminalGuard,
    tui_app::TuiApp,
};
use crate::{
    application::{
        dtos::{
            requests::DiscoverRunInputsRequest,
            responses::{ExecuteActionResponse, RunSummaryResponse},
        },
        ports::{
            inbound::{
                list_actions_port::ListActionsPort, list_workflows_port::ListWorkflowsPort,
                run_action_port::RunActionPort, run_workflow_port::RunWorkflowPort,
            },
            outbound::{RunInputsDiscovererPort, SettingsStorePort, StepTextCodecPort},
        },
    },
    cli::TuiProgressStream,
    domain::{
        Repository, Settings,
        value_objects::{RepoPath, RepositoryName},
    },
    handlers::{RunActionHandler, RunHandler, SingleWorkflowRun},
    infrastructure::{
        HostSshForwardingSettingsPort, logging::FailureLogPathStore, steps::JsonStepTextCodec,
    },
    tui::components::PROJECT_EMBLEM,
};

#[derive(Default)]
pub enum TuiLoopState {
    #[default]
    Idle,
    InputConfigurationPending,
    ActionInputConfigurationPending,
    Running {
        task: RunTask,
    },
    Cancelling {
        task: RunTask,
    },
    ActionRunning {
        task: ActionTask,
    },
    ActionCancelling {
        task: ActionTask,
    },
}

impl TuiLoopState {
    pub fn new() -> Self {
        Self::default()
    }
}

pub struct TuiRunner {
    list_workflows_port: Arc<dyn ListWorkflowsPort>,
    list_actions_port: Arc<dyn ListActionsPort>,
    run_workflow_port: Arc<dyn RunWorkflowPort>,
    run_action_port: Option<Arc<dyn RunActionPort>>,
    step_text_codec: Arc<dyn StepTextCodecPort>,
    progress_stream: Option<TuiProgressStream>,
    discover_run_inputs_port: Option<Arc<dyn RunInputsDiscovererPort>>,
    failure_log_path_store: Option<FailureLogPathStore>,
    settings: Settings,
    settings_store: Option<Arc<dyn SettingsStorePort>>,
    host_ssh_settings: Option<Arc<dyn HostSshForwardingSettingsPort>>,
}

impl TuiRunner {
    pub fn new(
        list_workflows_port: Arc<dyn ListWorkflowsPort>,
        list_actions_port: Arc<dyn ListActionsPort>,
        run_workflow_port: Arc<dyn RunWorkflowPort>,
    ) -> Self {
        Self {
            list_workflows_port,
            list_actions_port,
            run_workflow_port,
            run_action_port: None,
            step_text_codec: Arc::new(JsonStepTextCodec),
            progress_stream: None,
            discover_run_inputs_port: None,
            failure_log_path_store: None,
            settings: Settings::default(),
            settings_store: None,
            host_ssh_settings: None,
        }
    }

    pub fn with_action_port(mut self, run_action_port: Arc<dyn RunActionPort>) -> Self {
        self.run_action_port = Some(run_action_port);
        self
    }

    pub fn with_input_discovery(
        mut self,
        discover_run_inputs_port: Arc<dyn RunInputsDiscovererPort>,
    ) -> Self {
        self.discover_run_inputs_port = Some(discover_run_inputs_port);
        self
    }

    pub fn with_progress_stream(mut self, progress_stream: TuiProgressStream) -> Self {
        self.progress_stream = Some(progress_stream);
        self
    }
    pub fn with_failure_log_path_store(
        mut self,
        failure_log_path_store: FailureLogPathStore,
    ) -> Self {
        self.failure_log_path_store = Some(failure_log_path_store);
        self
    }
    pub fn with_settings(
        mut self,
        settings: Settings,
        store: Option<Arc<dyn SettingsStorePort>>,
    ) -> Self {
        self.settings = settings;
        self.settings_store = store;
        self
    }

    pub fn with_host_ssh_settings(
        mut self,
        settings: Arc<dyn HostSshForwardingSettingsPort>,
    ) -> Self {
        self.host_ssh_settings = Some(settings);
        self
    }
    pub async fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        let mut app = self.build_app()?;
        let _guard = TerminalGuard::enter()?;
        let mut terminal = Self::init_terminal()?;
        self.activate_tui_progress();
        let result = self.run_event_loop(&mut terminal, &mut app).await;
        self.deactivate_tui_progress();
        result
    }

    fn activate_tui_progress(&self) {
        if let Some(stream) = &self.progress_stream {
            stream.activate_tui();
        }
    }

    fn deactivate_tui_progress(&self) {
        if let Some(stream) = &self.progress_stream {
            stream.deactivate_tui();
        }
    }

    fn build_app(&self) -> Result<TuiApp, Box<dyn std::error::Error>> {
        let current_dir = std::env::current_dir()?;
        let workflows_screen =
            ListWorkflowsScreen::from_handler(&*self.list_workflows_port, current_dir.clone())?;
        let actions_screen =
            ListActionsScreen::from_handler(&*self.list_actions_port, current_dir)?;
        Ok(TuiApp::new(
            workflows_screen.workflows().to_vec(),
            PROJECT_EMBLEM.to_string(),
        )
        .with_actions(actions_screen.actions().to_vec())
        .with_settings(self.settings.clone(), self.settings_store.clone())
        .with_optional_host_ssh_settings(self.host_ssh_settings.clone()))
    }

    /// Runs the given workflow (or all workflows when `None`) in the current
    /// directory and returns its run summary.
    pub async fn run_action(
        &self,
        action_ref: String,
        inputs: Vec<(String, String)>,
    ) -> Result<
        crate::application::dtos::responses::ExecuteActionResponse,
        Box<dyn std::error::Error>,
    > {
        let port = self
            .run_action_port
            .as_ref()
            .ok_or_else(|| std::io::Error::other("action execution is not configured"))?;
        RunActionHandler::handle(
            &**port,
            &*self.step_text_codec,
            action_ref,
            inputs,
            std::env::current_dir()?,
        )
        .await
    }

    pub async fn run_workflow(
        &self,
        workflow: Option<String>,
    ) -> Result<RunSummaryResponse, Box<dyn std::error::Error>> {
        let event = None;
        RunHandler::handle_with_event_and_inputs(
            &*self.run_workflow_port,
            std::env::current_dir()?,
            workflow,
            event,
            Vec::new(),
        )
        .await
    }

    fn init_terminal() -> Result<DefaultTerminal, Box<dyn std::error::Error>> {
        let backend = CrosstermBackend::new(std::io::stdout());
        Ok(Terminal::new(backend)?)
    }

    async fn run_event_loop(
        &self,
        terminal: &mut DefaultTerminal,
        app: &mut TuiApp,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut state = TuiLoopState::new();
        while app.screen() != TuiScreen::Exit {
            self.tick(terminal, app, &mut state).await?;
        }
        Ok(())
    }

    fn render_and_handle_input(
        terminal: &mut DefaultTerminal,
        app: &mut TuiApp,
    ) -> Result<(), Box<dyn std::error::Error>> {
        terminal.draw(|frame| app.render(frame))?;
        if let Some(key) = EventReader::read_key()? {
            app.handle_key(key);
        }
        Ok(())
    }

    async fn tick(
        &self,
        terminal: &mut DefaultTerminal,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::render_and_handle_input(terminal, app)?;
        self.process_event_loop_step(app, state).await
    }

    pub async fn process_event_loop_step(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.process_progress(app);
        self.process_cancel_request(app, state);
        self.process_finished_run(app, state).await?;
        self.process_run_request(app, state)?;
        self.process_configured_run_request(app, state)?;
        self.process_action_input_discovery(app, state)?;
        self.process_configured_action_request(app, state)?;
        self.process_finished_action(app, state).await?;
        Ok(())
    }

    fn process_progress(&self, app: &mut TuiApp) {
        let Some(stream) = &self.progress_stream else {
            return;
        };
        while let Some(line) = stream.try_recv() {
            if app.screen() == TuiScreen::RunAction && app.is_action_running() {
                app.record_action_progress(line);
            } else {
                app.record_progress(line);
            }
        }
    }

    fn process_action_input_discovery(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if app.screen() != TuiScreen::RunAction || app.is_action_picker() {
            if matches!(state, TuiLoopState::ActionInputConfigurationPending) {
                *state = TuiLoopState::Idle;
            }
            return Ok(());
        }
        if !matches!(state, TuiLoopState::Idle)
            || app.is_action_configuration_ready()
            || app.has_action_outcome()
            || !app.take_action_selection_request()
        {
            return Ok(());
        }
        let Some(discover) = &self.discover_run_inputs_port else {
            app.begin_action_configuration(Vec::new());
            return Ok(());
        };
        let action = app
            .selected_action()
            .ok_or_else(|| std::io::Error::other("no action selected"))?
            .to_owned();
        let repository_path = std::env::current_dir()?;
        let name = repository_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("repository")
            .to_owned();
        let repository =
            Repository::new(RepoPath::new(repository_path)?, RepositoryName::new(name)?);
        match discover.discover(DiscoverRunInputsRequest::for_action(action, repository)) {
            Ok(declarations) => app.begin_action_configuration(declarations),
            Err(error) => {
                app.begin_action_configuration(Vec::new());
                app.report_action_configuration_error(error.to_string());
            }
        }
        *state = TuiLoopState::ActionInputConfigurationPending;
        Ok(())
    }

    /// Starts the asynchronous standalone action task after the action screen
    /// has collected and validated its inputs. The task delegates request
    /// construction to [`RunActionHandler`], while this event loop remains
    /// responsible for progress, cancellation, and rendering the outcome.
    fn process_configured_action_request(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !matches!(
            state,
            TuiLoopState::ActionInputConfigurationPending | TuiLoopState::Idle
        ) || !app.is_action_configuration_ready()
        {
            return Ok(());
        }
        let Some((action, configuration)) = app.take_action_run_request() else {
            return Ok(());
        };
        let Some(port) = self.run_action_port.clone() else {
            app.record_action_outcome(
                ExecuteActionResponse::builder()
                    .exit_code(1)
                    .stderr("action execution is not configured".to_owned())
                    .build(),
            );
            *state = TuiLoopState::Idle;
            return Ok(());
        };
        let inputs = configuration.inputs().to_vec();
        let repository_path = std::env::current_dir()?;
        let codec = self.step_text_codec.clone();
        app.start_action_run();
        let handle = tokio::task::spawn_blocking(move || {
            RunActionHandler::handle_sync(&*port, &*codec, action, inputs, repository_path)
                .map_err(|error| error.to_string())
        });
        *state = TuiLoopState::ActionRunning {
            task: ActionTask::new(handle),
        };
        Ok(())
    }

    async fn process_finished_action(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let finished = match state {
            TuiLoopState::ActionRunning { task } | TuiLoopState::ActionCancelling { task } => {
                task.is_finished()
            }
            _ => return Ok(()),
        };
        if !finished {
            return Ok(());
        }
        let previous = std::mem::replace(state, TuiLoopState::Idle);
        match previous {
            TuiLoopState::ActionCancelling { task } => {
                let _ = task.into_handle().await;
            }
            TuiLoopState::ActionRunning { task } => {
                let outcome = match task.into_handle().await {
                    Ok(Ok(response)) => self.with_action_diagnostics_path(response),
                    Ok(Err(error)) => {
                        let response = ExecuteActionResponse::builder()
                            .exit_code(1)
                            .stderr(error)
                            .build();
                        self.with_action_diagnostics_path(response)
                    }
                    Err(error) if error.is_cancelled() => {
                        ExecuteActionResponse::note("Cancelled".to_owned())
                    }
                    Err(error) => self.with_action_diagnostics_path(
                        ExecuteActionResponse::builder()
                            .exit_code(1)
                            .stderr(format!("action task failed: {error}"))
                            .build(),
                    ),
                };
                app.record_action_outcome(outcome);
            }
            TuiLoopState::Idle
            | TuiLoopState::InputConfigurationPending
            | TuiLoopState::ActionInputConfigurationPending
            | TuiLoopState::Running { .. }
            | TuiLoopState::Cancelling { .. } => {}
        }
        Ok(())
    }

    fn with_action_diagnostics_path(
        &self,
        response: ExecuteActionResponse,
    ) -> ExecuteActionResponse {
        match self
            .failure_log_path_store
            .as_ref()
            .and_then(FailureLogPathStore::take_only)
        {
            Some(path) => response.with_diagnostics_path(path.display().to_string()),
            None => response,
        }
    }

    fn process_cancel_request(&self, app: &mut TuiApp, state: &mut TuiLoopState) {
        if !app.take_cancel_request() {
            return;
        }
        let previous_state = std::mem::replace(state, TuiLoopState::Idle);
        let workflow_cancelled = matches!(previous_state, TuiLoopState::Running { .. });
        match previous_state {
            TuiLoopState::Running { task } => {
                task.abort();
                self.take_failure_log_path(task.run_id());
                *state = TuiLoopState::Cancelling { task };
            }
            TuiLoopState::Cancelling { task } => {
                *state = TuiLoopState::Cancelling { task };
            }
            TuiLoopState::ActionRunning { task } => {
                task.abort();
                app.record_action_cancelled();
                *state = TuiLoopState::ActionCancelling { task };
            }
            TuiLoopState::ActionCancelling { task } => {
                *state = TuiLoopState::ActionCancelling { task };
            }
            TuiLoopState::Idle
            | TuiLoopState::InputConfigurationPending
            | TuiLoopState::ActionInputConfigurationPending => {}
        }
        if workflow_cancelled {
            app.record_run_outcome(Self::cancelled_summary());
        }
    }

    async fn process_finished_run(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let is_finished = match state {
            TuiLoopState::Running { task } | TuiLoopState::Cancelling { task } => {
                task.is_finished()
            }
            TuiLoopState::Idle
            | TuiLoopState::InputConfigurationPending
            | TuiLoopState::ActionInputConfigurationPending
            | TuiLoopState::ActionRunning { .. }
            | TuiLoopState::ActionCancelling { .. } => return Ok(()),
        };
        if !is_finished {
            return Ok(());
        }
        let previous_state = std::mem::replace(state, TuiLoopState::Idle);
        match previous_state {
            TuiLoopState::Cancelling { task } => {
                self.take_failure_log_path(task.run_id());
                Ok(())
            }
            TuiLoopState::Running { task } => {
                let (handle, run_id) = task.into_parts();
                let result = handle.await.map_err(|error| error.to_string())?;
                match result {
                    Ok(summary) => {
                        let summary = match self.take_failure_log_path(&run_id) {
                            Some(path) => summary.with_diagnostics_path(path.display().to_string()),
                            None => summary,
                        };
                        app.record_run_outcome(summary);
                        Ok(())
                    }
                    Err(error) => self.record_failed_run(app, &run_id, error),
                }
            }
            TuiLoopState::Idle
            | TuiLoopState::InputConfigurationPending
            | TuiLoopState::ActionInputConfigurationPending
            | TuiLoopState::ActionRunning { .. }
            | TuiLoopState::ActionCancelling { .. } => Ok(()),
        }
    }

    fn record_failed_run(
        &self,
        app: &mut TuiApp,
        run_id: &str,
        error: String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(failure_log_path) = self.take_failure_log_path(run_id) else {
            return Err(error.into());
        };
        app.record_run_outcome(
            Self::failed_summary().with_diagnostics_path(failure_log_path.display().to_string()),
        );
        Ok(())
    }

    fn take_failure_log_path(&self, run_id: &str) -> Option<PathBuf> {
        self.failure_log_path_store
            .as_ref()
            .and_then(|store| store.take(run_id))
    }

    fn failed_summary() -> RunSummaryResponse {
        RunSummaryResponse::new(
            "Workflow failed".to_owned(),
            Vec::new(),
            false,
            Duration::ZERO,
        )
    }

    fn process_run_request(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !matches!(state, TuiLoopState::Idle) || !app.take_run_request() {
            return Ok(());
        }
        let events = app.selected_workflow_events();
        app.begin_run_configuration(events.clone(), Vec::new());
        if events.is_empty() {
            app.report_configuration_error(
                "Error: Workflow declares no supported events".to_owned(),
            );
        }
        Ok(())
    }

    fn process_configured_run_request(
        &self,
        app: &mut TuiApp,
        state: &mut TuiLoopState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if matches!(state, TuiLoopState::InputConfigurationPending)
            && !app.has_configuration_error()
        {
            *state = TuiLoopState::Idle;
        }
        if matches!(
            state,
            TuiLoopState::Running { .. }
                | TuiLoopState::Cancelling { .. }
                | TuiLoopState::ActionRunning { .. }
                | TuiLoopState::ActionCancelling { .. }
        ) {
            return Ok(());
        }
        let Some(configuration) = app.take_configured_run_request() else {
            return Ok(());
        };
        let workflow = app.selected_workflow_name().map(ToString::to_string);
        if self.prepare_input_configuration(app, &workflow, configuration.event(), state)? {
            return Ok(());
        }
        let port = self.run_workflow_port.clone();
        let repository_path = std::env::current_dir()?;
        app.start_run();
        *state = TuiLoopState::Running {
            task: Self::spawn_workflow_task(
                port,
                repository_path,
                workflow,
                configuration.event().to_string(),
                configuration.inputs().to_vec(),
                self.settings.clone(),
            ),
        };
        Ok(())
    }

    fn prepare_input_configuration(
        &self,
        app: &mut TuiApp,
        workflow: &Option<String>,
        event: &str,
        state: &mut TuiLoopState,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if matches!(state, TuiLoopState::InputConfigurationPending) {
            return Ok(false);
        }
        let Some(discover_port) = self.discover_run_inputs_port.as_ref() else {
            return Ok(false);
        };
        let declarations = RunHandler::discover_inputs_with_settings(
            &**discover_port,
            std::env::current_dir()?,
            workflow.clone(),
            Some(event.to_string()),
            &self.settings,
        );
        match declarations {
            Ok(declarations) if !declarations.is_empty() => {
                app.begin_run_configuration(vec![event.to_string()], declarations);
                *state = TuiLoopState::InputConfigurationPending;
                Ok(true)
            }
            Err(error) => {
                app.begin_run_configuration(vec![event.to_string()], Vec::new());
                app.report_configuration_error(error.to_string());
                Ok(true)
            }
            Ok(_) => Ok(false),
        }
    }

    fn spawn_workflow_task(
        port: Arc<dyn RunWorkflowPort>,
        repository_path: PathBuf,
        workflow: Option<String>,
        event: String,
        inputs: Vec<(String, String)>,
        settings: Settings,
    ) -> RunTask {
        let run_id = RunHandler::new_run_id();
        let run = SingleWorkflowRun::new(repository_path, workflow, Some(event), inputs, &run_id)
            .with_settings(&settings);
        let handle = tokio::spawn(async move {
            RunHandler::execute(&*port, run)
                .await
                .map_err(|error| error.to_string())
        });
        RunTask::new(handle, run_id)
    }

    fn cancelled_summary() -> RunSummaryResponse {
        RunSummaryResponse::new("Cancelled".to_owned(), Vec::new(), false, Duration::ZERO)
    }
}

#[cfg(test)]
#[path = "../../tests/tui/tui_runner_private_tests.rs"]
mod tui_runner_tests;
