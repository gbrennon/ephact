#[path = "run_handler_tests/discover_inputs_fake.rs"]
mod discover_inputs_fake;
#[path = "run_handler_tests/recording_run_workflow_port.rs"]
mod recording_run_workflow_port;
#[path = "run_handler_tests/rejecting_read_terminal.rs"]
mod rejecting_read_terminal;
#[path = "run_handler_tests/scripted_terminal.rs"]
mod scripted_terminal;
#[path = "run_handler_tests/unused_run_all_workflows_port.rs"]
mod unused_run_all_workflows_port;
#[path = "run_handler_tests/workflow_list_port_fake.rs"]
mod workflow_list_port_fake;

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {

    use std::time::Duration;

    use ephact::{
        application::dtos::responses::{
            JobSummaryResponse, RunInputDeclarationResponse, RunInputSourceResponse,
            RunSummaryResponse, WorkflowListItemResponse,
        },
        presentation::{
            cli::CliParser,
            components::terminal::SystemTerminal,
            handlers::{PreflightPorts, RunHandler},
        },
    };

    use super::{
        discover_inputs_fake::DiscoverInputsFake,
        recording_run_workflow_port::RecordingRunWorkflowPort,
        rejecting_read_terminal::RejectingReadTerminal, scripted_terminal::ScriptedTerminal,
        unused_run_all_workflows_port::UnusedRunAllWorkflowsPort,
        workflow_list_port_fake::WorkflowListPortFake,
    };
    use crate::common::fakes::{
        fake_list_workflows_port::FakeListWorkflowsPort,
        stub_run_all_workflows_port::StubRunAllWorkflowsPort,
        stub_run_workflow_port::StubRunWorkflowPort,
    };

    fn summary(success: bool) -> RunSummaryResponse {
        RunSummaryResponse::new(
            "test".to_owned(),
            vec![JobSummaryResponse::new(
                "job".to_owned(),
                None,
                vec![],
                success,
            )],
            success,
            Duration::ZERO,
        )
    }

    #[tokio::test]
    async fn handle_success() {
        let args = CliParser::parse_run_test_args(&[]);
        let wf_port = StubRunWorkflowPort {
            result: Ok(summary(true)),
        };
        let all_wf_port = StubRunAllWorkflowsPort {
            result: Ok(summary(true)),
        };
        let terminal = SystemTerminal;
        let list_port = FakeListWorkflowsPort::new();
        assert!(
            RunHandler::handle_cli(args, &wf_port, &all_wf_port, &list_port, &terminal)
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn handle_propagates_workflow_failure() {
        let args = CliParser::parse_run_test_args(&[]);
        let wf_port = StubRunWorkflowPort {
            result: Ok(summary(false)),
        };
        let all_wf_port = StubRunAllWorkflowsPort {
            result: Ok(summary(false)),
        };
        let terminal = SystemTerminal;
        let list_port = FakeListWorkflowsPort::new();
        let err = RunHandler::handle_cli(args, &wf_port, &all_wf_port, &list_port, &terminal)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("workflow failed"));
    }

    #[tokio::test]
    async fn handle_propagates_port_error() {
        let args = CliParser::parse_run_test_args(&[]);
        let wf_port = StubRunWorkflowPort {
            result: Err("port failure".into()),
        };
        let all_wf_port = StubRunAllWorkflowsPort {
            result: Err("port failure".into()),
        };
        let terminal = SystemTerminal;
        let list_port = FakeListWorkflowsPort::new();
        let err = RunHandler::handle_cli(args, &wf_port, &all_wf_port, &list_port, &terminal)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("port failure"));
    }

    #[tokio::test]
    async fn non_interactive_execution_does_not_read_stdin() {
        let args = CliParser::parse_run_test_args(&[]);
        let wf_port = StubRunWorkflowPort {
            result: Ok(summary(true)),
        };
        let all_wf_port = StubRunAllWorkflowsPort {
            result: Ok(summary(true)),
        };
        let list_port = FakeListWorkflowsPort::new();
        let terminal = RejectingReadTerminal;

        let result =
            RunHandler::handle_with_output(args, &wf_port, &all_wf_port, &list_port, &terminal)
                .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn interactive_selection_supplies_the_pull_request_event() {
        let args = CliParser::parse_run_test_args(&["--interactive"]);
        let run_port = RecordingRunWorkflowPort::new();
        let all_run_port = UnusedRunAllWorkflowsPort;
        let list_port = WorkflowListPortFake::new(vec![WorkflowListItemResponse::new(
            Some("CI".into()),
            Some("ci.yml".into()),
            vec!["pull_request".into()],
        )]);
        let terminal = ScriptedTerminal::new(vec!["1\n", "\n"]);

        RunHandler::handle_with_output(args, &run_port, &all_run_port, &list_port, &terminal)
            .await
            .unwrap();

        let requests = run_port.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].workflow(), Some("CI"));
        assert_eq!(requests[0].event(), Some("pull_request"));
    }

    #[tokio::test]
    async fn interactive_literal_input_is_forwarded() {
        let args = CliParser::parse_run_test_args(&["--interactive"]);
        let run_port = RecordingRunWorkflowPort::new();
        let all_run_port = UnusedRunAllWorkflowsPort;
        let list_port = WorkflowListPortFake::new(vec![WorkflowListItemResponse::new(
            Some("CI".into()),
            Some("ci.yml".into()),
            vec!["pull_request".into()],
        )]);
        let terminal = ScriptedTerminal::new(vec!["1\n", "environment=staging\n", "\n"]);

        RunHandler::handle_with_output(args, &run_port, &all_run_port, &list_port, &terminal)
            .await
            .unwrap();

        let requests = run_port.requests();
        assert_eq!(requests[0].inputs()[0].0.as_str(), "environment");
        assert_eq!(requests[0].inputs()[0].1.as_str(), "staging");
    }

    #[tokio::test]
    async fn interactive_environment_input_is_resolved_and_forwarded() {
        let variable = "CARGO_MANIFEST_DIR";
        let input = format!("environment=env:{variable}\n");
        let args = CliParser::parse_run_test_args(&["--interactive"]);
        let run_port = RecordingRunWorkflowPort::new();
        let all_run_port = UnusedRunAllWorkflowsPort;
        let list_port = WorkflowListPortFake::new(vec![WorkflowListItemResponse::new(
            Some("CI".into()),
            Some("ci.yml".into()),
            vec!["pull_request".into()],
        )]);
        let terminal = ScriptedTerminal::new(vec!["1\n", input.as_str(), "\n"]);

        RunHandler::handle_with_output(args, &run_port, &all_run_port, &list_port, &terminal)
            .await
            .unwrap();

        let requests = run_port.requests();
        assert_eq!(requests[0].inputs()[0].0.as_str(), "environment");
        assert_eq!(
            requests[0].inputs()[0].1.as_str(),
            std::env::var(variable).expect("Cargo sets the manifest directory")
        );
    }

    #[tokio::test]
    async fn interactive_missing_environment_input_fails_clearly() {
        let variable = missing_environment_variable_name();
        let input = format!("environment=env:{variable}\n");
        let args = CliParser::parse_run_test_args(&["--interactive"]);
        let run_port = RecordingRunWorkflowPort::new();
        let all_run_port = UnusedRunAllWorkflowsPort;
        let list_port = WorkflowListPortFake::new(vec![WorkflowListItemResponse::new(
            Some("CI".into()),
            Some("ci.yml".into()),
            vec!["pull_request".into()],
        )]);
        let terminal = ScriptedTerminal::new(vec!["1\n", input.as_str()]);

        let error =
            RunHandler::handle_with_output(args, &run_port, &all_run_port, &list_port, &terminal)
                .await
                .unwrap_err();

        assert!(error.to_string().contains(&variable));
        assert!(run_port.requests().is_empty());
    }

    fn missing_environment_variable_name() -> String {
        (0..)
            .map(|index| format!("EPHACT_MISSING_INTERACTIVE_INPUT_{index}"))
            .find(|name| std::env::var(name).is_err())
            .expect("a test environment variable name must be available")
    }

    #[tokio::test]
    async fn interactive_lists_only_pull_request_workflows() {
        let args = CliParser::parse_run_test_args(&["--interactive"]);
        let run_port = RecordingRunWorkflowPort::new();
        let all_run_port = UnusedRunAllWorkflowsPort;
        let list_port = WorkflowListPortFake::new(vec![
            WorkflowListItemResponse::new(
                Some("Merge".into()),
                Some("merge.yml".into()),
                vec!["merge_group".into()],
            ),
            WorkflowListItemResponse::new(
                Some("CI".into()),
                Some("ci.yml".into()),
                vec!["pull_request".into()],
            ),
        ]);
        let terminal = ScriptedTerminal::new(vec!["1\n", "\n"]);

        RunHandler::handle_with_output(args, &run_port, &all_run_port, &list_port, &terminal)
            .await
            .unwrap();

        assert!(terminal.written_text().contains("CI"));
        assert!(!terminal.written_text().contains("Merge"));
        assert_eq!(run_port.requests()[0].workflow(), Some("CI"));
    }

    fn declared_preflight_inputs() -> Vec<RunInputDeclarationResponse> {
        vec![
            RunInputDeclarationResponse::new(
                "cache-key-prefix".to_owned(),
                RunInputSourceResponse::Action("./.forgejo/actions/cache-rust-deps".into()),
                Some("Prefix for the cache key".into()),
                true,
                None,
            ),
            RunInputDeclarationResponse::new(
                "rustc-version".to_owned(),
                RunInputSourceResponse::Action("./.forgejo/actions/cache-rust-deps".into()),
                Some("Rust compiler version".into()),
                false,
                Some("stable".into()),
            ),
        ]
    }

    #[tokio::test]
    async fn interactive_preflight_prompts_for_each_declared_input() {
        let args = CliParser::parse_run_test_args(&["--interactive"]);
        let run_port = RecordingRunWorkflowPort::new();
        let all_run_port = UnusedRunAllWorkflowsPort;
        let discovery_port = DiscoverInputsFake::new(declared_preflight_inputs());
        let list_port = WorkflowListPortFake::new(vec![WorkflowListItemResponse::new(
            Some("CI".into()),
            Some("ci.yml".into()),
            vec!["pull_request".into()],
        )]);
        let terminal = ScriptedTerminal::new(vec!["1\n", "ephact\n", "stable\n"]);

        RunHandler::handle_with_preflight_output(
            args,
            &run_port,
            &all_run_port,
            PreflightPorts::new(&discovery_port, &list_port, &terminal),
        )
        .await
        .unwrap();
        assert_preflight_inputs(&run_port);
        assert_preflight_prompts(&terminal);
    }

    fn assert_preflight_inputs(run_port: &RecordingRunWorkflowPort) {
        let requests = run_port.requests();
        assert_eq!(requests[0].inputs()[0].0.as_str(), "cache-key-prefix");
        assert_eq!(requests[0].inputs()[0].1.as_str(), "ephact");
        assert_eq!(requests[0].inputs()[1].0.as_str(), "rustc-version");
        assert_eq!(requests[0].inputs()[1].1.as_str(), "stable");
    }

    fn assert_preflight_prompts(terminal: &ScriptedTerminal) {
        let output = terminal.written_text();
        assert!(output.contains("Name: cache-key-prefix"));
        assert!(output.contains("Description: Prefix for the cache key"));
        assert!(output.contains("Value for cache-key-prefix"));
        assert!(output.contains("Name: rustc-version"));
        assert!(output.contains("Description: Rust compiler version"));
    }
}
