use ephact_domain::messages::events::StepFinishedPayload;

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

impl StepRecord {
    pub fn from_payload(payload: &StepFinishedPayload) -> Self {
        Self {
            workflow_name: payload.workflow_name().to_owned(),
            job_id: payload.job_id().to_owned(),
            step_name: payload.step_name().to_owned(),
            success: payload.success(),
            exit_code: payload.exit_code(),
            stdout: payload.stdout().to_owned(),
            stderr: payload.stderr().to_owned(),
        }
    }

    pub fn details(&self) -> (&str, &str, &str, bool, Option<i64>, &str, &str) {
        (
            &self.workflow_name,
            &self.job_id,
            &self.step_name,
            self.success,
            self.exit_code,
            &self.stdout,
            &self.stderr,
        )
    }
}
