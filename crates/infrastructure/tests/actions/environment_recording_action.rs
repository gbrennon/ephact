use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use ephact_infrastructure::application::{
    dtos::{requests::RunActionRequest, responses::ExecuteActionResponse},
    errors::RunActionError,
    ports::inbound::RunActionPort,
};
type RecordedExecution = (String, HashMap<String, String>);
type RecordedExecutions = Arc<Mutex<Vec<RecordedExecution>>>;

pub struct EnvironmentRecordingAction {
    executions: RecordedExecutions,
}

impl EnvironmentRecordingAction {
    pub fn new(executions: RecordedExecutions) -> Self {
        Self { executions }
    }
}
impl RunActionPort for EnvironmentRecordingAction {
    fn execute(&self, request: RunActionRequest) -> Result<ExecuteActionResponse, RunActionError> {
        self.executions
            .lock()
            .unwrap()
            .push((request.action_ref().to_owned(), request.env().clone()));
        Ok(ExecuteActionResponse::note("done".to_owned()))
    }
}
