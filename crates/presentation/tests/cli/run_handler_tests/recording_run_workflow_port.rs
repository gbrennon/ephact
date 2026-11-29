use std::{future::Future, pin::Pin, sync::Mutex, time::Duration};

use ephact::application::{
    dtos::{
        requests::RunWorkflowRequest,
        responses::{JobSummaryResponse, RunSummaryResponse},
    },
    errors::ApplicationError,
    ports::inbound::RunWorkflowPort,
};

pub struct RecordingRunWorkflowPort {
    requests: Mutex<Vec<RunWorkflowRequest>>,
}

impl RecordingRunWorkflowPort {
    pub fn new() -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
        }
    }

    pub fn requests(&self) -> Vec<RunWorkflowRequest> {
        self.requests.lock().expect("request lock").clone()
    }
}

impl RunWorkflowPort for RecordingRunWorkflowPort {
    fn execute(
        &self,
        request: RunWorkflowRequest,
    ) -> Pin<Box<dyn Future<Output = Result<RunSummaryResponse, ApplicationError>> + Send + '_>>
    {
        self.requests.lock().expect("request lock").push(request);
        Box::pin(async {
            Ok(RunSummaryResponse::new(
                "test".to_owned(),
                vec![JobSummaryResponse::new(
                    "job".to_owned(),
                    None,
                    vec![],
                    true,
                )],
                true,
                Duration::ZERO,
            ))
        })
    }
}
