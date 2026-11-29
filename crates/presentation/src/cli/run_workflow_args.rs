use std::path::PathBuf;

use clap::Args;

use super::input_parser::InputParser;
use crate::{
    domain::{
        Repository, Settings, WorkflowRunConfig,
        value_objects::{WorkflowEvent, WorkflowInput, WorkflowPath},
    },
    infrastructure::RepositoryResolver,
};

/// Arguments for running one named workflow directly.
#[derive(Args)]
pub struct RunWorkflowArgs {
    /// Top-level workflow name or workflow file to execute.
    workflow: String,
    /// Event to simulate. When omitted, an interactive terminal is prompted.
    #[arg(long)]
    event: Option<String>,
    /// Workflow inputs in `KEY=VALUE` format (repeatable).
    #[arg(long = "input", value_name = "KEY=VALUE")]
    inputs: Vec<String>,
    /// Repository to run from.
    #[arg(long, default_value = ".")]
    path: PathBuf,
    #[arg(long = "allow-repo-writes")]
    allow_repo_writes: bool,
    #[arg(long = "allow-real-container")]
    allow_real_container: bool,
    #[arg(long = "allow-real-fetcher")]
    allow_real_fetcher: bool,
    #[arg(long = "allow-network")]
    allow_network: bool,
}

impl RunWorkflowArgs {
    pub fn workflow(&self) -> &str {
        &self.workflow
    }

    pub fn event(&self) -> Option<&str> {
        self.event.as_deref()
    }

    pub fn inputs(&self) -> &[String] {
        &self.inputs
    }
    pub fn allow_network(&self) -> bool {
        self.allow_network
    }

    pub fn to_domain(&self) -> Result<(WorkflowRunConfig, Repository), Box<dyn std::error::Error>> {
        let repository = RepositoryResolver::resolve_from_path(self.path.clone())?;
        let config = self.inputs.iter().try_fold(
            WorkflowRunConfig::new().with_workflow(WorkflowPath::new(self.workflow.clone())),
            |config, input| {
                let (key, value) = InputParser::parse_key_value(input)?;
                Ok::<_, Box<dyn std::error::Error>>(
                    config.add_input(WorkflowInput::new(key, value)),
                )
            },
        )?;
        let config = match &self.event {
            Some(event) => config.with_event(WorkflowEvent::new(event.clone())),
            None => config,
        };
        Ok((
            config
                .with_allow_repo_writes(self.allow_repo_writes)
                .with_allow_real_container(self.allow_real_container)
                .with_allow_real_fetcher(self.allow_real_fetcher)
                .with_allow_network(self.allow_network),
            repository,
        ))
    }

    pub fn with_settings(self, settings: &Settings) -> Self {
        Self {
            allow_repo_writes: self.allow_repo_writes || settings.allow_repo_writes(),
            allow_real_container: self.allow_real_container || settings.allow_real_container(),
            allow_real_fetcher: self.allow_real_fetcher || settings.allow_real_fetcher(),
            allow_network: self.allow_network || settings.allow_network(),
            ..self
        }
    }
}
