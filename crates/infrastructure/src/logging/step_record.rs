use crate::domain::messages::events::StepFinishedPayload;

#[derive(Debug, Clone)]
pub struct StepRecord {
    workflow_name: String,
    job_id: String,
    step_name: String,
    success: bool,
    exit_code: Option<i64>,
    stdout: String,
    stderr: String,
}
impl From<&StepFinishedPayload> for StepRecord {
    fn from(payload: &StepFinishedPayload) -> Self {
        Self {
            workflow_name: payload.workflow_name().to_string(),
            job_id: payload.job_id().to_string(),
            step_name: payload.step_name().to_string(),
            success: payload.success(),
            exit_code: payload.exit_code(),
            stdout: payload.stdout().to_string(),
            stderr: payload.stderr().to_string(),
        }
    }
}

impl StepRecord {
    pub fn identity(&self) -> (&str, &str, &str) {
        (&self.workflow_name, &self.job_id, &self.step_name)
    }

    pub fn outcome(&self) -> (bool, Option<i64>) {
        (self.success, self.exit_code)
    }

    pub fn output(&self) -> (&str, &str) {
        (&self.stdout, &self.stderr)
    }
}
