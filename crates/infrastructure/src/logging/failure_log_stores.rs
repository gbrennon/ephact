use super::{
    failure_log_error_store::FailureLogErrorStore, failure_log_path_store::FailureLogPathStore,
    failure_log_retention_store::FailureLogRetentionStore,
};

/// Shared stores used to report failure diagnostics.
#[derive(Clone)]
pub struct FailureLogStores {
    error_store: FailureLogErrorStore,
    path_store: FailureLogPathStore,
    retention_store: FailureLogRetentionStore,
}

impl FailureLogStores {
    /// Creates empty stores for failure diagnostics.
    pub fn new() -> Self {
        Self {
            error_store: FailureLogErrorStore::new(),
            path_store: FailureLogPathStore::new(),
            retention_store: FailureLogRetentionStore::new(),
        }
    }

    /// Returns the shared log-write error store.
    pub fn error_store(&self) -> FailureLogErrorStore {
        self.error_store.clone()
    }

    /// Combines caller-owned stores for composition-root wiring.
    pub fn from_stores(
        error_store: FailureLogErrorStore,
        path_store: FailureLogPathStore,
        retention_store: FailureLogRetentionStore,
    ) -> Self {
        Self {
            error_store,
            path_store,
            retention_store,
        }
    }

    /// Returns the shared diagnostics path store.
    pub fn path_store(&self) -> FailureLogPathStore {
        self.path_store.clone()
    }

    /// Returns the shared retention configuration store.
    pub fn retention_store(&self) -> FailureLogRetentionStore {
        self.retention_store.clone()
    }
}

impl Default for FailureLogStores {
    fn default() -> Self {
        Self::new()
    }
}
