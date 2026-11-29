use std::sync::Arc;

use crate::{
    application::{
        dtos::{requests::ExecuteStepRequest, responses::ExecutedStepResponse},
        errors::ExecuteStepError,
        ports::outbound::{
            StepCommandHandlerPort, StepTextCodecPort, container_port::ContainerPort,
        },
    },
    domain::{errors::StepError, messages::commands::ExecuteStepPayload},
    steps::{ExecuteStepFactory, JsonStepTextCodec},
};

pub struct StepCommandHandler {
    executor_factory: ExecuteStepFactory,
}

impl StepCommandHandler {
    fn step_error(error: ExecuteStepError) -> StepError {
        StepError::new(error.message())
            .with_stdout(error.stdout())
            .with_stderr(error.stderr())
    }

    pub fn new(executor_factory: ExecuteStepFactory) -> Self {
        Self { executor_factory }
    }

    pub fn handle(
        &self,
        cmd: ExecuteStepPayload,
        container: Arc<dyn ContainerPort>,
    ) -> Result<ExecutedStepResponse, StepError> {
        let (step, env, context, repo_path) = cmd.into_parts();
        let req =
            ExecuteStepRequest::new(JsonStepTextCodec.encode(&step)?, context, repo_path, env);
        let executor = (self.executor_factory)(container);
        executor.execute(req).map_err(Self::step_error)
    }
}

impl StepCommandHandlerPort for StepCommandHandler {
    fn handle(
        &self,
        command: ExecuteStepPayload,
        container: Arc<dyn ContainerPort>,
    ) -> Result<ExecutedStepResponse, StepError> {
        StepCommandHandler::handle(self, command, container)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_error_preserves_message_and_captured_output() {
        let error = ExecuteStepError::Step(
            StepError::new("script failed")
                .with_stdout("captured stdout")
                .with_stderr("captured stderr"),
        );

        let mapped = StepCommandHandler::step_error(error);

        assert_eq!(mapped.message(), "script failed");
        assert_eq!(mapped.stdout(), "captured stdout");
        assert_eq!(mapped.stderr(), "captured stderr");
    }
}
