#[derive(Debug, Clone)]
pub struct EarlyFailureRecord {
    workflow_name: Option<String>,
    error: String,
}

impl EarlyFailureRecord {
    pub fn new(workflow_name: Option<String>, error: String) -> Self {
        Self {
            workflow_name,
            error,
        }
    }

    pub fn workflow_name(&self) -> Option<&str> {
        self.workflow_name.as_deref()
    }

    pub fn error(&self) -> &str {
        &self.error
    }
}
