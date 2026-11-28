use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
};

use super::{
    run_action_request_defaults::RunActionRequestDefaults,
    run_action_request_input::RunActionRequestInput,
};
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
}
impl RunActionRequestDefaults for RunActionRequest {
    fn with_default_environment(mut self, defaults: HashMap<String, String>) -> Self {
        for (key, value) in defaults {
            self.env.entry(key).or_insert(value);
        }
        let environment = ContextValue::mapping(
            self.env
                .iter()
                .map(|(key, value)| (key.clone(), ContextValue::text(value.clone()))),
        );
        self.context = self.context.with_root("env", environment);
        self
    }
}
#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{RunActionRequest, RunActionRequestDefaults, RunActionRequestInput};
    use crate::{
        domain::value_objects::EvaluationContext,
        dtos::requests::run_action_execution_input::RunActionExecutionInput,
    };

    #[test]
    fn default_environment_preserves_explicit_values_in_environment_and_context() {
        let request = RunActionRequest::new(RunActionRequestInput::new(
            "action".to_owned(),
            "step".to_owned(),
            RunActionExecutionInput::new(
                "/repo".into(),
                HashMap::from([("MODE".to_owned(), "explicit".to_owned())]),
                EvaluationContext::new(),
            ),
        ))
        .with_default_environment(HashMap::from([
            ("MODE".to_owned(), "default".to_owned()),
            ("PATH".to_owned(), "/bin".to_owned()),
        ]));

        assert_eq!(
            request.env().get("MODE").map(String::as_str),
            Some("explicit")
        );
        assert_eq!(
            request
                .context()
                .get("env")
                .and_then(|env| env.property("MODE"))
                .and_then(|mode| mode.as_text()),
            Some("explicit")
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
