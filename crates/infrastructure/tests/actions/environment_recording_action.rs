use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use ephact_infrastructure::application::{
    dtos::{requests::RunActionRequest, responses::ExecuteActionResponse},
    errors::RunActionError,
    ports::inbound::RunActionPort,
};

pub struct EnvironmentRecordingAction {
    executions: Arc<Mutex<Vec<(String, HashMap<String, String>)>>>,
}

impl EnvironmentRecordingAction {
    pub fn new(executions: Arc<Mutex<Vec<(String, HashMap<String, String>)>>>) -> Self {
        Self { executions }
    }

    pub fn executions(&self) -> Arc<Mutex<Vec<(String, HashMap<String, String>)>>> {
        self.executions.clone()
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
