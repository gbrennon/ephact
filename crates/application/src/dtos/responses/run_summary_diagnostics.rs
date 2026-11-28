/// Exposes the optional diagnostic artifact attached to a workflow summary.
pub trait RunSummaryDiagnostics: Sized {
    fn diagnostics_path(&self) -> Option<&str>;

    fn with_diagnostics_path(self, path: String) -> Self;
}
