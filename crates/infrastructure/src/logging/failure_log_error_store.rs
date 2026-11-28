use std::sync::{Arc, Mutex};

/// Shared status for filesystem failures encountered while writing diagnostics.
#[derive(Clone, Default)]
pub struct FailureLogErrorStore {
    errors: Arc<Mutex<Vec<String>>>,
}

impl FailureLogErrorStore {
    /// Creates an empty error store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a log-write failure for reporting by the CLI.
    pub fn record(&self, error: impl Into<String>) {
        if let Ok(mut errors) = self.errors.lock() {
            errors.push(error.into());
        }
    }

    /// Returns and clears all errors recorded since the previous read.
    pub fn read_and_clear(&self) -> Vec<String> {
        self.errors
            .lock()
            .map(|mut errors| std::mem::take(&mut *errors))
            .unwrap_or_default()
    }
}
