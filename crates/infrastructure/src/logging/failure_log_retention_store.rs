use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

const DEFAULT_FAILURE_LOG_RETENTION_HOURS: u64 = 24;

/// Shared runtime configuration for failure-log retention.
#[derive(Clone)]
pub struct FailureLogRetentionStore {
    hours: Arc<Mutex<u64>>,
}

impl Default for FailureLogRetentionStore {
    fn default() -> Self {
        Self {
            hours: Arc::new(Mutex::new(DEFAULT_FAILURE_LOG_RETENTION_HOURS)),
        }
    }
}

impl FailureLogRetentionStore {
    /// Creates a retention store with the default number of hours.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies the active failure-log retention in hours.
    pub fn apply_hours(&self, hours: u64) {
        if let Ok(mut current) = self.hours.lock() {
            *current = hours;
        }
    }

    /// Returns the active failure-log retention in hours.
    pub fn hours(&self) -> u64 {
        self.hours
            .lock()
            .map(|hours| *hours)
            .unwrap_or(DEFAULT_FAILURE_LOG_RETENTION_HOURS)
    }

    pub fn retention_duration(hours: u64) -> Duration {
        Duration::from_secs(hours.saturating_mul(60 * 60))
    }
}
