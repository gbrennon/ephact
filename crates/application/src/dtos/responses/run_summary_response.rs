/// Workflow run summary.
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

    pub fn diagnostics_path(&self) -> Option<&str> {
        self.diagnostics_path.as_deref()
    }

    pub fn with_diagnostics_path(self, path: String) -> Self {
        Self {
            diagnostics_path: Some(path),
            ..self
        }
    }

    pub fn into_parts(
        self,
    ) -> (
        String,
        Vec<crate::dtos::responses::JobSummaryResponse>,
        bool,
        std::time::Duration,
        Option<String>,
    ) {
        (
            self.name,
            self.job_summaries,
            self.success,
            self.duration,
            self.diagnostics_path,
        )
    }
}
