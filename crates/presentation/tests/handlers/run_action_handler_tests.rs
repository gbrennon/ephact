use std::{collections::HashMap, path::PathBuf};

use ephact::{
    application::{dtos::responses::ExecuteActionResponse, ports::outbound::StepTextCodecPort},
    domain::value_objects::{ContextValue, EvaluationContext},
    infrastructure::steps::JsonStepTextCodec,
    presentation::handlers::RunActionHandler,
};

#[path = "recording_run_action_port.rs"]
mod recording_run_action_port;

use recording_run_action_port::RecordingRunActionPort;

#[tokio::test]
async fn handle_delegates_selected_action_without_workflow_selection() {
    let response = ExecuteActionResponse::new(0, "done".to_owned(), String::new());
    let port = RecordingRunActionPort::new(response.clone());
    let repository_path = PathBuf::from("/repo");

    let actual = RunActionHandler::handle(
        &port,
        &JsonStepTextCodec,
        "actions/checkout@v4".to_owned(),
        vec![("ref".to_owned(), "main".to_owned())],
        repository_path.clone(),
    )
    .await
    .expect("action should run");

    assert_eq!(actual, response);
    let request = port.request();
    assert_eq!(request.action_ref(), "actions/checkout@v4");
    assert_eq!(request.repo_path(), repository_path);
    assert!(request.env().is_empty());
    let step = JsonStepTextCodec
        .decode(request.step())
        .expect("serialized action step");
    assert_eq!(step.uses(), Some("actions/checkout@v4"));
    assert_eq!(
        step.with(),
        &HashMap::from([(String::from("ref"), String::from("main"))])
    );
    assert_eq!(
        request.context(),
        &EvaluationContext::new().with_root(
            "inputs",
            ContextValue::mapping([(String::from("ref"), ContextValue::text("main"))]),
        )
    );
}

#[tokio::test]
async fn handle_with_preflight_passes_canonical_repository_path_to_execution() {
    use ephact::{
        application::{
            dtos::requests::DiscoverRunInputsRequest, errors::DiscoverRunInputsError,
            ports::outbound::RunInputsDiscovererPort,
        },
        presentation::components::terminal::SystemTerminal,
    };

    struct EmptyDiscovery;

    impl RunInputsDiscovererPort for EmptyDiscovery {
        fn discover(
            &self,
            _request: DiscoverRunInputsRequest,
        ) -> Result<
            Vec<ephact::application::dtos::responses::RunInputDeclarationResponse>,
            DiscoverRunInputsError,
        > {
            Ok(Vec::new())
        }
    }

    let response = ExecuteActionResponse::new(0, "done".to_owned(), String::new());
    let port = RecordingRunActionPort::new(response.clone());
    let actual = RunActionHandler::handle_with_preflight(
        &port,
        &JsonStepTextCodec,
        &EmptyDiscovery,
        "actions/checkout@v4".to_owned(),
        Vec::new(),
        PathBuf::from("."),
        &SystemTerminal,
    )
    .await
    .expect("action should run");

    assert_eq!(actual, response);
    assert_eq!(
        port.request().repo_path(),
        &std::env::current_dir().expect("current repository")
    );
}

#[tokio::test]
async fn handle_with_preflight_prompts_for_missing_required_action_input() {
    use std::{cell::RefCell, io};

    use ephact::{
        application::{
            dtos::{
                requests::DiscoverRunInputsRequest,
                responses::{RunInputDeclarationResponse, RunInputSourceResponse},
            },
            errors::DiscoverRunInputsError,
            ports::outbound::RunInputsDiscovererPort,
        },
        presentation::components::terminal::Terminal,
    };

    struct Discovery;

    impl RunInputsDiscovererPort for Discovery {
        fn discover(
            &self,
            _request: DiscoverRunInputsRequest,
        ) -> Result<Vec<RunInputDeclarationResponse>, DiscoverRunInputsError> {
            Ok(vec![RunInputDeclarationResponse::new(
                "environment".to_owned(),
                RunInputSourceResponse::Action("./actions/deploy".to_owned()),
                None,
                true,
                None,
            )])
        }
    }

    struct TerminalInput {
        reads: RefCell<Vec<String>>,
    }

    impl Terminal for TerminalInput {
        fn dimensions(&self) -> (usize, usize) {
            (80, 24)
        }

        fn write_text(&self, _text: &str) -> io::Result<()> {
            Ok(())
        }

        fn read_line(&self) -> io::Result<String> {
            Ok(self.reads.borrow_mut().pop().unwrap_or_default())
        }
    }

    let response = ExecuteActionResponse::new(0, "done".to_owned(), String::new());
    let port = RecordingRunActionPort::new(response.clone());
    let terminal = TerminalInput {
        reads: RefCell::new(vec!["staging".to_owned()]),
    };

    let actual = RunActionHandler::handle_with_preflight(
        &port,
        &JsonStepTextCodec,
        &Discovery,
        "./actions/deploy".to_owned(),
        Vec::new(),
        std::env::current_dir().expect("current repository"),
        &terminal,
    )
    .await
    .expect("required action input should be collected");

    assert_eq!(actual, response);
    let request = port.request();
    let step = JsonStepTextCodec
        .decode(request.step())
        .expect("serialized action step");
    assert_eq!(
        step.with(),
        &HashMap::from([(String::from("environment"), String::from("staging"))])
    );
}
