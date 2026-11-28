use super::{EarlyFailureRecord, StepRecord};

#[derive(Debug, Clone)]
pub struct FailureLogState {
    repository_path: String,
    steps: Vec<StepRecord>,
    early_errors: Vec<EarlyFailureRecord>,
    success: bool,
}

pub enum FailureLogStateUpdate {
    Step(StepRecord),
    EarlyFailure(EarlyFailureRecord),
    RepositoryPath(String),
    Success(bool),
}

impl FailureLogState {
    pub fn new(repository_path: String) -> Self {
        Self {
            repository_path,
            steps: Vec::new(),
            early_errors: Vec::new(),
            success: false,
        }
    }

    pub fn record(&mut self, update: FailureLogStateUpdate) {
        match update {
            FailureLogStateUpdate::Step(step) => self.steps.push(step),
            FailureLogStateUpdate::EarlyFailure(failure) => self.early_errors.push(failure),
            FailureLogStateUpdate::RepositoryPath(path) => self.repository_path = path,
            FailureLogStateUpdate::Success(success) => self.success = success,
        }
    }

    pub fn details(&self) -> (&str, &[StepRecord], &[EarlyFailureRecord], bool) {
        (
            &self.repository_path,
            &self.steps,
            &self.early_errors,
            self.success,
        )
    }
}
