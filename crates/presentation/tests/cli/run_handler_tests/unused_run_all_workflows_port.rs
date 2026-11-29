use ephact::application::{
    dtos::{requests::RunAllWorkflowsRequest, responses::RunSummaryResponse},
    errors::ApplicationError,
    ports::inbound::RunAllWorkflowsPort,
};

pub struct UnusedRunAllWorkflowsPort;

impl RunAllWorkflowsPort for UnusedRunAllWorkflowsPort {
    fn execute(
        &self,
        _request: RunAllWorkflowsRequest,
    ) -> Result<RunSummaryResponse, ApplicationError> {
        Err(ApplicationError::Workflow(
            "all workflows should not run interactively".to_string(),
        ))
    }
}
