use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
};

use super::run_action_request_input::RunActionRequestInput;
use crate::domain::value_objects::{ContextValue, EvaluationContext};

/// Request for running an action step with repository and evaluation data.
#[derive(Clone)]
pub struct RunActionRequest {
    action_ref: String,
    step: String,
    repo_path: PathBuf,
    env: HashMap<String, String>,
    context: EvaluationContext,
}

impl RunActionRequest {
    /// Creates a request from its input value.
    pub fn new(input: RunActionRequestInput) -> Self {
        let (action_ref, step, execution) = input.into_parts();
        let (repo_path, env, context) = execution.into_parts();
        Self {
            action_ref,
            step,
            repo_path,
            env,
            context,
        }
    }

    /// Returns the action reference.
    pub fn action_ref(&self) -> &str {
        &self.action_ref
    }

    /// Returns the step name.
    pub fn step(&self) -> &str {
        &self.step
    }

    /// Returns the repository path.
    pub fn repo_path(&self) -> &Path {
        &self.repo_path
    }

    /// Returns the environment entries.
    pub fn env(&self) -> &HashMap<String, String> {
        &self.env
    }

    /// Returns the evaluation context.
    pub fn context(&self) -> &EvaluationContext {
        &self.context
    }
    /// Adds missing environment defaults and exposes the final environment to expressions.
    pub fn with_default_environment(mut self, defaults: HashMap<String, String>) -> Self {
        for (key, value) in defaults {
            self.env.entry(key).or_insert(value);
        }
        self.context = self.context.with_root(
            "env",
            ContextValue::mapping(
                self.env
                    .iter()
                    .map(|(key, value)| (key.clone(), ContextValue::text(value.clone()))),
            ),
        );
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::requests::RunActionExecutionInput;

    #[test]
    fn with_default_environment_preserves_explicit_values_and_updates_context() {
        let request = RunActionRequest::new(RunActionRequestInput::new(
            "./action".to_owned(),
            "step".to_owned(),
            RunActionExecutionInput::new(
                "/repo".into(),
                [("MODE".to_owned(), "explicit".to_owned())]
                    .into_iter()
                    .collect(),
                EvaluationContext::new(),
            ),
        ));
        let defaults = [
            ("MODE".to_owned(), "default".to_owned()),
            ("GITHUB_PATH".to_owned(), "/tmp/.ephact_path".to_owned()),
        ]
        .into_iter()
        .collect();

        let request = request.with_default_environment(defaults);

        assert_eq!(
            request.env().get("MODE").map(String::as_str),
            Some("explicit")
        );
        assert_eq!(
            request.env().get("GITHUB_PATH").map(String::as_str),
            Some("/tmp/.ephact_path")
        );
        assert_eq!(
            request
                .context()
                .get("env")
                .and_then(|value| value.property("MODE"))
                .and_then(ContextValue::as_text),
            Some("explicit")
        );
        assert_eq!(
            request
                .context()
                .get("env")
                .and_then(|value| value.property("GITHUB_PATH"))
                .and_then(ContextValue::as_text),
            Some("/tmp/.ephact_path")
        );
    }
}

impl fmt::Debug for RunActionRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RunActionRequest")
            .field("action_ref", &self.action_ref)
            .field("repo_path", &self.repo_path)
            .finish_non_exhaustive()
    }
}
