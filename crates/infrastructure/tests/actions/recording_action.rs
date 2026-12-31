use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use ephact_infrastructure::application::{
    dtos::responses::ExecuteActionResponse, errors::RunActionError, ports::inbound::RunActionPort,
};

pub struct RecordingAction {
    pub refs: Arc<Mutex<Vec<String>>>,
    pub environments: Arc<Mutex<Vec<HashMap<String, String>>>>,
}

impl RunActionPort for RecordingAction {
    fn execute(
        &self,
        request: ephact_infrastructure::application::dtos::requests::RunActionRequest,
    ) -> Result<ExecuteActionResponse, RunActionError> {
        self.refs
            .lock()
            .unwrap()
            .push(request.action_ref().to_owned());
        self.environments
            .lock()
            .unwrap()
            .push(request.env().clone());
        Ok(ExecuteActionResponse::note("done".to_owned()))
    }
}
