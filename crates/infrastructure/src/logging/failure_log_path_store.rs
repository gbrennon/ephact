use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Shared store of diagnostics paths created during a run.
#[derive(Clone, Default)]
pub struct FailureLogPathStore {
    paths: Arc<Mutex<HashMap<String, PathBuf>>>,
}

impl FailureLogPathStore {
    /// Creates an empty path store.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, run_id: &str, path: PathBuf) {
        if let Ok(mut paths) = self.paths.lock() {
            paths.insert(run_id.to_string(), path);
        }
    }

    /// Returns and removes the diagnostics path for a run, if one was written.
    pub fn take(&self, run_id: &str) -> Option<PathBuf> {
        self.paths.lock().ok()?.remove(run_id)
    }

    /// Returns and clears every path currently held by the store.
    pub fn read_and_clear(&self) -> HashMap<String, PathBuf> {
        self.paths
            .lock()
            .map(|mut paths| std::mem::take(&mut *paths))
            .unwrap_or_default()
    }

    /// Returns and removes the only stored diagnostics path.
    ///
    /// Ambiguous stores are left untouched so a caller cannot attach another
    /// run's diagnostics to the current result.
    pub fn take_only(&self) -> Option<PathBuf> {
        let mut paths = self.paths.lock().ok()?;
        if paths.len() != 1 {
            return None;
        }
        paths.drain().next().map(|(_, path)| path)
    }
}
