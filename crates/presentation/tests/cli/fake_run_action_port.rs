use ephact::application::{
    dtos::{requests::RunActionRequest, responses::ExecuteActionResponse},
    errors::RunActionError,
    ports::inbound::RunActionPort,
};

pub struct FakeRunActionPort;

impl RunActionPort for FakeRunActionPort {
    fn execute(&self, _request: RunActionRequest) -> Result<ExecuteActionResponse, RunActionError> {
        Ok(ExecuteActionResponse::new(
            0,
            "action complete".to_owned(),
            String::new(),
        ))
    }
}
