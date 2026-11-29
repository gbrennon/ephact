use ephact::application::{
    dtos::{
        requests::ListWorkflowsRequest,
        responses::{ListWorkflowsResponse, WorkflowListItemResponse},
    },
    errors::ListWorkflowsError,
    ports::inbound::ListWorkflowsPort,
};

pub struct WorkflowListPortFake {
    response: ListWorkflowsResponse,
}

impl WorkflowListPortFake {
    pub fn new(workflows: Vec<WorkflowListItemResponse>) -> Self {
        Self {
            response: ListWorkflowsResponse::new(workflows),
        }
    }
}

impl ListWorkflowsPort for WorkflowListPortFake {
    fn execute(
        &self,
        _request: ListWorkflowsRequest,
    ) -> Result<ListWorkflowsResponse, ListWorkflowsError> {
        Ok(self.response.clone())
    }
}
