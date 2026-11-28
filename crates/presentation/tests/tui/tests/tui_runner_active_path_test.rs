#[cfg(test)]
mod tests {
    use super::super::{FailureLogScenario, RunTask, TuiLoopState, render_text};
    use crate::application::{
        dtos::responses::RunSummaryResponse, ports::outbound::DomainEventHandlerPort,
    };

    #[tokio::test]
    async fn successful_tui_run_consumes_and_renders_diagnostics_path() {
        let run_id = "run-tui-success";
        let mut scenario = FailureLogScenario::new(&[]);
        scenario
            .handler
            .handle(&crate::domain::messages::events::Event::RunStarted(
                crate::domain::messages::events::RunStartedPayload::new(
                    run_id.to_owned(),
                    "/repo/project".to_owned(),
                ),
            ));
        scenario
            .handler
            .handle(&crate::domain::messages::events::Event::StepFinished(
                crate::domain::messages::events::StepFinishedPayload::new(
                    run_id.to_owned(),
                    crate::domain::messages::events::StepFinishedDetails::new(
                        "Build".to_owned(),
                        "build".to_owned(),
                        "compile".to_owned(),
                        true,
                        Some(0),
                    )
                    .with_stdout("success output".to_owned()),
                ),
            ));
        scenario.handler.handle(
            &crate::domain::messages::events::Event::WorkflowRunCompleted(
                crate::domain::messages::events::WorkflowRunCompletedPayload::new(
                    run_id.to_owned(),
                    "/repo/project".to_owned(),
                    Vec::new(),
                    true,
                ),
            ),
        );

        let handle = tokio::spawn(async {
            Ok::<RunSummaryResponse, String>(RunSummaryResponse::new(
                "Build".to_owned(),
                Vec::new(),
                true,
                std::time::Duration::ZERO,
            ))
        });
        let run_task = RunTask::new(handle, run_id.to_owned());
        let mut state = TuiLoopState::Running { task: run_task };
        tokio::task::yield_now().await;

        let result = scenario
            .runner
            .process_finished_run(&mut scenario.app, &mut state)
            .await;

        assert!(result.is_ok());
        let text = render_text(&scenario.app).replace([' ', '│'], "");
        assert!(
            text.contains(&format!(
                "Rundiagnostics:{}",
                scenario.path(run_id).display()
            )),
            "rendered TUI: {text:?}"
        );
        assert!(scenario.handler.path_store().take(run_id).is_none());
        scenario.cleanup();
    }

    #[tokio::test]
    async fn failed_tui_run_renders_complete_log_path_when_execution_returns_error() {
        let run_id = "run-tui-failure";
        let mut scenario = FailureLogScenario::new(&[run_id]);
        let handle = tokio::spawn(async {
            Err::<RunSummaryResponse, String>("workflow could not be read".to_string())
        });
        let run_task = RunTask::new(handle, run_id.to_string());
        let mut state = TuiLoopState::Running { task: run_task };
        tokio::task::yield_now().await;

        let result = scenario
            .runner
            .process_finished_run(&mut scenario.app, &mut state)
            .await;

        assert!(result.is_ok());
        let text = render_text(&scenario.app).replace([' ', '│'], "");
        assert!(
            text.contains(&format!(
                "Rundiagnostics:{}",
                scenario.path(run_id).display()
            )),
            "rendered TUI: {text:?}"
        );
        scenario.cleanup();
    }
}
