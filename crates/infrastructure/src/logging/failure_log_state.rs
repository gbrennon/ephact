use super::{early_failure_record::EarlyFailureRecord, step_record::StepRecord};

#[derive(Debug, Clone)]
pub struct FailureLogState {
    repository_path: String,
    steps: Vec<StepRecord>,
    early_errors: Vec<EarlyFailureRecord>,
}

impl FailureLogState {
    pub fn new(repository_path: String) -> Self {
        Self {
            repository_path,
            steps: Vec::new(),
            early_errors: Vec::new(),
        }
    }

    pub fn ensure_repository_path(&mut self, repository_path: &str) {
        if self.repository_path.is_empty() {
            self.repository_path = repository_path.to_string();
        }
    }
    pub fn record_step(&mut self, step: StepRecord) {
        self.steps.push(step);
    }

    pub fn record_early_failure(&mut self, workflow_name: Option<String>, error: String) {
        self.early_errors
            .push(EarlyFailureRecord::new(workflow_name, error));
    }

    pub fn records(&self) -> (&str, &[StepRecord], &[EarlyFailureRecord]) {
        (&self.repository_path, &self.steps, &self.early_errors)
    }
}
