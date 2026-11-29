use std::path::PathBuf;

use clap::Args;

use super::input_parser::InputParser;

/// Arguments for running one action directly.
#[derive(Args)]
pub struct RunActionArgs {
    /// Local action reference or remote action reference to execute.
    action_ref: String,
    /// Action inputs in `KEY=VALUE` format (repeatable).
    #[arg(long = "input", value_name = "KEY=VALUE")]
    inputs: Vec<String>,
    /// Repository used to resolve local actions.
    #[arg(long, default_value = ".")]
    path: PathBuf,
}

impl RunActionArgs {
    pub fn action_ref(&self) -> &str {
        &self.action_ref
    }

    pub fn inputs(&self) -> &[String] {
        &self.inputs
    }

    pub fn repository_path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn to_domain(&self) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
        self.inputs
            .iter()
            .map(|input| InputParser::parse_key_value(input).map_err(Into::into))
            .collect()
    }
}
