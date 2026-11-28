use super::run_summary_diagnostics::RunSummaryDiagnostics;
#[derive(Debug, Clone, PartialEq)]
pub struct RunSummaryResponse {
    name: String,
    job_summaries: Vec<crate::dtos::responses::JobSummaryResponse>,
    success: bool,
    duration: std::time::Duration,
    diagnostics_path: Option<String>,
}

impl RunSummaryResponse {
    pub fn new(
        name: String,
        job_summaries: Vec<crate::dtos::responses::JobSummaryResponse>,
        success: bool,
        duration: std::time::Duration,
    ) -> Self {
        Self {
            name,
            job_summaries,
            success,
            duration,
            diagnostics_path: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn job_summaries(&self) -> &[crate::dtos::responses::JobSummaryResponse] {
        &self.job_summaries
    }

    pub fn success(&self) -> bool {
        self.success
    }

    pub fn duration(&self) -> std::time::Duration {
        self.duration
    }

    pub fn into_parts(
        self,
    ) -> (
        String,
        Vec<crate::dtos::responses::JobSummaryResponse>,
        bool,
        std::time::Duration,
    ) {
        (self.name, self.job_summaries, self.success, self.duration)
    }
}
impl RunSummaryDiagnostics for RunSummaryResponse {
    fn diagnostics_path(&self) -> Option<&str> {
        self.diagnostics_path.as_deref()
    }

    fn with_diagnostics_path(mut self, path: String) -> Self {
        self.diagnostics_path = Some(path);
        self
    }
}
