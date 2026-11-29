use std::{collections::HashMap, path::PathBuf};

use crate::{
    application::{
        dtos::{
            requests::{DiscoverRunInputsRequest, RunActionRequest, RunActionRequestInput},
            responses::ExecuteActionResponse,
        },
        ports::{
            inbound::RunActionPort,
            outbound::{RunInputsDiscovererPort, StepTextCodecPort},
        },
    },
    cli::InputCollector,
    components::terminal::Terminal,
    domain::value_objects::{WorkflowInput, WorkflowRunConfig},
    infrastructure::RepositoryResolver,
};

/// Handles execution of one selected action without constructing a workflow.
pub struct RunActionHandler;

impl RunActionHandler {
    /// Executes one action through the application action port.
    pub async fn handle_with_preflight(
        port: &dyn RunActionPort,
        step_codec: &dyn StepTextCodecPort,
        discover_run_inputs_port: &dyn RunInputsDiscovererPort,
        action_ref: String,
        inputs: Vec<(String, String)>,
        repository_path: PathBuf,
        terminal: &dyn Terminal,
    ) -> Result<ExecuteActionResponse, Box<dyn std::error::Error>> {
        let config = inputs
            .into_iter()
            .fold(WorkflowRunConfig::new(), |config, (key, value)| {
                config.add_input(WorkflowInput::new(key, value))
            });
        let repository = RepositoryResolver::resolve_from_path(repository_path)?;
        let resolved_repository_path = repository.path().as_path().to_path_buf();
        let declarations =
            discover_run_inputs_port.discover(DiscoverRunInputsRequest::for_action_with_inputs(
                action_ref.clone(),
                repository,
                config.inputs().to_vec(),
            ))?;
        let collector = InputCollector::new(terminal);
        let mut config = config;
        if !collector.should_skip_prompting(&declarations, false) {
            collector.collect_declared_inputs(&mut config, &declarations, false)?;
        }
        let inputs = config
            .inputs()
            .iter()
            .map(|input| (input.key().to_owned(), input.value().to_owned()))
            .collect();
        Self::handle_sync(
            port,
            step_codec,
            action_ref,
            inputs,
            resolved_repository_path,
        )
    }

    pub async fn handle(
        port: &dyn RunActionPort,
        step_codec: &dyn StepTextCodecPort,
        action_ref: String,
        inputs: Vec<(String, String)>,
        repository_path: PathBuf,
    ) -> Result<ExecuteActionResponse, Box<dyn std::error::Error>> {
        Self::handle_sync(port, step_codec, action_ref, inputs, repository_path)
    }

    pub fn handle_sync(
        port: &dyn RunActionPort,
        step_codec: &dyn StepTextCodecPort,
        action_ref: String,
        inputs: Vec<(String, String)>,
        repository_path: PathBuf,
    ) -> Result<ExecuteActionResponse, Box<dyn std::error::Error>> {
        let inputs = inputs.into_iter().collect::<HashMap<_, _>>();
        let input =
            RunActionRequestInput::for_action(action_ref, inputs, repository_path, step_codec)?;
        Ok(port.execute(RunActionRequest::new(input))?)
    }
}
