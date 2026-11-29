use std::{ffi::OsString, sync::Arc};

use super::{
    super::components::{
        ProjectBranding, SplashQuotes,
        banner::Banner,
        box_component::BoxComponent,
        content::ContentComponent,
        terminal::{SystemTerminal, Terminal},
    },
    cli_parser::CliParser,
    command::Command,
    run_progress_handler::TuiProgressStream,
    settings_set_args::{SettingName, SettingsCommand},
};
use crate::{
    application::ports::{
        inbound::{
            list_actions_port::ListActionsPort, list_workflows_port::ListWorkflowsPort,
            run_action_port::RunActionPort, run_all_workflows_port::RunAllWorkflowsPort,
            run_workflow_port::RunWorkflowPort,
            show_project_branding_info_port::ShowProjectBrandingInfoPort,
        },
        outbound::{RunInputsDiscovererPort, SettingsStorePort, StepTextCodecPort},
    },
    domain::{InterfaceMode, Marker, MarkerPreset, NavigationMode, Settings},
    handlers::{
        DiagnosticStores, ListActionsHandler, ListWorkflowsHandler, PreflightPorts,
        RunActionHandler, RunHandler,
    },
    infrastructure::{HostSshForwardingSettingsPort, steps::JsonStepTextCodec},
    tui::TuiRunner,
};

pub struct Cli {
    run_workflow_port: Arc<dyn RunWorkflowPort>,
    run_all_workflows_port: Box<dyn RunAllWorkflowsPort>,
    run_action_port: Option<Arc<dyn RunActionPort>>,
    step_text_codec: Arc<dyn StepTextCodecPort>,
    discover_run_inputs_port: Arc<dyn RunInputsDiscovererPort>,
    list_workflows_port: Arc<dyn ListWorkflowsPort>,
    list_actions_port: Arc<dyn ListActionsPort>,
    show_project_branding_info_port: Box<dyn ShowProjectBrandingInfoPort>,
    failure_log_error_store: crate::infrastructure::logging::FailureLogErrorStore,
    failure_log_path_store: crate::infrastructure::logging::FailureLogPathStore,
    failure_log_retention_store: crate::infrastructure::logging::FailureLogRetentionStore,
    tui_runner: TuiRunner,
    settings: Settings,
    settings_store: Option<Arc<dyn SettingsStorePort>>,
    host_ssh_settings: Option<Arc<dyn HostSshForwardingSettingsPort>>,
}
pub use super::cli_dependencies::{
    CliDependencies, CliListDependencies, CliParts, CliRunDependencies,
};

impl Cli {
    pub fn new(dependencies: CliDependencies) -> Self {
        Self::new_with_failure_stores(
            dependencies,
            crate::infrastructure::logging::FailureLogStores::new(),
        )
    }

    pub fn new_with_failure_stores(
        dependencies: CliDependencies,
        failure_log_stores: crate::infrastructure::logging::FailureLogStores,
    ) -> Self {
        let (
            run_workflow_port,
            run_all_workflows_port,
            discover_run_inputs_port,
            list_workflows_port,
            list_actions_port,
            show_project_branding_info_port,
        ) = dependencies.into_parts();
        let run_workflow_port: Arc<dyn RunWorkflowPort> = Arc::from(run_workflow_port);
        let discover_run_inputs_port: Arc<dyn RunInputsDiscovererPort> =
            Arc::from(discover_run_inputs_port);
        let list_workflows_port: Arc<dyn ListWorkflowsPort> = Arc::from(list_workflows_port);
        let list_actions_port: Arc<dyn ListActionsPort> = Arc::from(list_actions_port);
        let step_text_codec: Arc<dyn StepTextCodecPort> = Arc::new(JsonStepTextCodec);
        let tui_runner = TuiRunner::new(
            list_workflows_port.clone(),
            list_actions_port.clone(),
            run_workflow_port.clone(),
        )
        .with_input_discovery(discover_run_inputs_port.clone())
        .with_failure_log_path_store(failure_log_stores.path_store());
        Self {
            run_workflow_port,
            run_all_workflows_port,
            run_action_port: None,
            step_text_codec,
            discover_run_inputs_port,
            list_workflows_port,
            list_actions_port,
            show_project_branding_info_port,
            failure_log_error_store: failure_log_stores.error_store(),
            failure_log_path_store: failure_log_stores.path_store(),
            failure_log_retention_store: failure_log_stores.retention_store(),
            tui_runner,
            settings: Settings::default(),
            settings_store: None,
            host_ssh_settings: None,
        }
    }

    pub fn new_with_failure_stores_and_progress_stream(
        dependencies: CliDependencies,
        failure_log_stores: crate::infrastructure::logging::FailureLogStores,
        progress_stream: TuiProgressStream,
    ) -> Self {
        let mut cli = Self::new_with_failure_stores(dependencies, failure_log_stores);
        cli.tui_runner = cli.tui_runner.with_progress_stream(progress_stream);
        cli
    }

    pub fn with_action_port(mut self, port: Box<dyn RunActionPort>) -> Self {
        let port: Arc<dyn RunActionPort> = Arc::from(port);
        self.run_action_port = Some(port.clone());
        self.tui_runner = self.tui_runner.with_action_port(port);
        self
    }

    pub fn with_settings(
        mut self,
        settings: Settings,
        settings_store: Arc<dyn SettingsStorePort>,
    ) -> Self {
        self.settings = settings.clone();
        self.failure_log_retention_store
            .apply_hours(settings.failure_log_retention_hours());
        self.settings_store = Some(settings_store.clone());
        self.tui_runner = self
            .tui_runner
            .with_settings(settings, Some(settings_store));
        self
    }
    pub fn with_host_ssh_settings(
        mut self,
        settings: Arc<dyn HostSshForwardingSettingsPort>,
    ) -> Self {
        self.host_ssh_settings = Some(settings.clone());
        self.tui_runner = self.tui_runner.with_host_ssh_settings(settings);
        self
    }
}

impl Cli {
    pub fn run<I, T>(self, args: I) -> Result<(), Box<dyn std::error::Error>>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let runtime = tokio::runtime::Runtime::new()?;
        let result = runtime.block_on(self.run_async(args));
        runtime.shutdown_background();
        result
    }

    async fn run_async<I, T>(self, args: I) -> Result<(), Box<dyn std::error::Error>>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let terminal = SystemTerminal;
        let output = self.run_with_terminal_async(args, &terminal).await?;
        print!("{output}");
        Ok(())
    }
    pub fn run_with_terminal<I, T>(
        self,
        args: I,
        terminal: &dyn Terminal,
    ) -> Result<String, Box<dyn std::error::Error>>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let runtime = tokio::runtime::Runtime::new()?;
        let result = runtime.block_on(self.run_with_terminal_async(args, terminal));
        runtime.shutdown_background();
        result
    }

    async fn run_with_terminal_async<I, T>(
        self,
        args: I,
        terminal: &dyn Terminal,
    ) -> Result<String, Box<dyn std::error::Error>>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let is_tui_command =
            CliParser::try_parse_invocation_from(&args).is_ok_and(|parser| parser.is_tui_command());
        if is_tui_command {
            self.run_tui().await?;
            return Ok(String::new());
        }
        self.execute_cli(args, terminal).await
    }

    async fn run_tui(&self) -> Result<(), Box<dyn std::error::Error>> {
        self.tui_runner.run().await
    }
    async fn execute_cli(
        &self,
        args: Vec<OsString>,
        terminal: &dyn Terminal,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let force_cli = Self::is_cli_command(&args);
        let parse_args = Self::remove_cli_command(args);
        let parsed = CliParser::try_parse_from(parse_args);
        let cli = match parsed {
            Ok(cli) => cli,
            Err(error) => {
                self.show_project_branding_info_port.execute()?;
                return Self::render_parse_error(error);
            }
        };
        self.dispatch_parsed_cli(cli, terminal, force_cli).await
    }

    fn is_cli_command(args: &[OsString]) -> bool {
        args.get(1).is_some_and(|arg| arg == "cli")
    }

    fn remove_cli_command(mut args: Vec<OsString>) -> Vec<OsString> {
        if Self::is_cli_command(&args) {
            args.remove(1);
        }
        args
    }

    async fn dispatch_parsed_cli(
        &self,
        cli: CliParser,
        terminal: &dyn Terminal,
        force_cli: bool,
    ) -> Result<String, Box<dyn std::error::Error>> {
        if !cli.has_explicit_command() {
            return if force_cli {
                Ok(CliParser::build_command().render_long_help().to_string())
            } else {
                self.execute_default_interface().await
            };
        }
        self.execute_explicit_command(cli.command(), terminal).await
    }

    async fn execute_default_interface(&self) -> Result<String, Box<dyn std::error::Error>> {
        if self.settings.default_interface() == InterfaceMode::Tui {
            self.run_tui().await?;
            return Ok(String::new());
        }
        Ok(CliParser::build_command().render_long_help().to_string())
    }

    async fn execute_explicit_command(
        &self,
        command: Command,
        terminal: &dyn Terminal,
    ) -> Result<String, Box<dyn std::error::Error>> {
        match command {
            Command::Cli => Ok(CliParser::build_command().render_long_help().to_string()),
            Command::Settings(settings) => self.execute_settings(settings),
            command => {
                let branding = self.show_project_branding_info_port.execute()?;
                let mut output = BoxComponent::centered(
                    Banner::new(&branding, ProjectBranding::CLI_HINT),
                    terminal,
                )
                .with_title(SplashQuotes::random())
                .render();
                self.execute_command(command, terminal, &mut output).await?;
                Ok(output)
            }
        }
    }

    fn render_parse_error(e: clap::Error) -> Result<String, Box<dyn std::error::Error>> {
        if e.kind() == clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            || !e.use_stderr()
        {
            Ok(e.to_string())
        } else {
            Err(e.to_string().into())
        }
    }

    fn execute_settings(
        &self,
        command: SettingsCommand,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let store = self
            .settings_store
            .as_ref()
            .ok_or_else(|| std::io::Error::other("settings store is not configured"))?;
        match command {
            SettingsCommand::Show => self.show_settings(&**store),
            SettingsCommand::Reset => self.reset_settings(&**store),
            SettingsCommand::Set(arguments) => self.persist_setting(&**store, arguments),
        }
    }

    fn show_settings(
        &self,
        store: &dyn SettingsStorePort,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let settings = store.read_settings()?;
        let forward_ssh = self.read_forward_ssh()?;
        Ok(Self::render_settings(
            &settings,
            &store.config_path(),
            forward_ssh,
        ))
    }

    fn reset_settings(
        &self,
        store: &dyn SettingsStorePort,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let settings = Settings::default();
        if let Some(host_ssh_settings) = &self.host_ssh_settings {
            host_ssh_settings.reset_settings()?;
        } else {
            store.write_settings(&settings)?;
        }
        Ok(Self::render_settings(
            &settings,
            &store.config_path(),
            false,
        ))
    }

    fn persist_setting(
        &self,
        store: &dyn SettingsStorePort,
        arguments: super::settings_set_args::SettingsSetArgs,
    ) -> Result<String, Box<dyn std::error::Error>> {
        match arguments.name() {
            SettingName::ForwardSsh => self.persist_forward_ssh(store, arguments.value()),
            _ => self.persist_domain_setting(store, arguments),
        }
    }

    fn persist_domain_setting(
        &self,
        store: &dyn SettingsStorePort,
        arguments: super::settings_set_args::SettingsSetArgs,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let settings =
            Self::update_setting(store.read_settings()?, arguments.name(), arguments.value())?;
        store.write_settings(&settings)?;
        Ok(Self::render_settings(
            &settings,
            &store.config_path(),
            self.read_forward_ssh()?,
        ))
    }

    fn persist_forward_ssh(
        &self,
        store: &dyn SettingsStorePort,
        value: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let enabled = Self::parse_bool(value)?;
        self.write_forward_ssh(enabled)?;
        let settings = store.read_settings()?;
        Ok(Self::render_settings(
            &settings,
            &store.config_path(),
            enabled,
        ))
    }

    fn write_forward_ssh(&self, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
        let host_ssh_settings = self
            .host_ssh_settings
            .as_ref()
            .ok_or_else(|| std::io::Error::other("SSH settings store is not configured"))?;
        host_ssh_settings.write_forward_ssh(enabled)?;
        Ok(())
    }

    fn read_forward_ssh(&self) -> Result<bool, Box<dyn std::error::Error>> {
        Ok(self
            .host_ssh_settings
            .as_ref()
            .map(|settings| settings.read_forward_ssh())
            .transpose()?
            .unwrap_or(false))
    }

    fn update_setting(
        settings: Settings,
        name: SettingName,
        value: &str,
    ) -> Result<Settings, String> {
        match name {
            SettingName::DefaultInterface => match value {
                "tui" => Ok(settings.with_default_interface(InterfaceMode::Tui)),
                "cli" => Ok(settings.with_default_interface(InterfaceMode::Cli)),
                _ => Err("default-interface must be tui or cli".to_string()),
            },
            SettingName::NavigationMode => value
                .parse::<NavigationMode>()
                .map(|mode| settings.with_navigation_mode(mode))
                .map_err(|_| "navigation-mode must be standard, vim, or emacs".to_string()),
            SettingName::AllowRepoWrites => {
                Self::update_bool(settings, value, Settings::with_allow_repo_writes)
            }
            SettingName::AllowRealContainer => {
                Self::update_bool(settings, value, Settings::with_allow_real_container)
            }
            SettingName::AllowRealFetcher => {
                Self::update_bool(settings, value, Settings::with_allow_real_fetcher)
            }
            SettingName::AllowNetwork => {
                Self::update_bool(settings, value, Settings::with_allow_network)
            }
            SettingName::Preserve => Self::update_bool(settings, value, Settings::with_preserve),
            SettingName::Verbose => Self::update_bool(settings, value, Settings::with_verbose),
            SettingName::Interactive => {
                Self::update_bool(settings, value, Settings::with_interactive)
            }
            SettingName::AllWorkflows => {
                Self::update_bool(settings, value, Settings::with_all_workflows)
            }
            SettingName::FailureLogRetentionHours => {
                let hours = value.parse::<u64>().map_err(|_| {
                    format!("failure-log-retention-hours must be a positive integer: {value}")
                })?;
                settings
                    .with_failure_log_retention_hours(hours)
                    .map_err(|error| format!("failure-log-retention-hours: {error}"))
            }
            SettingName::Marker => Ok(settings.with_marker(Self::parse_marker(value))),
            SettingName::ForwardSsh => {
                Err("forward-ssh is stored outside domain settings".to_string())
            }
        }
    }

    fn update_bool(
        settings: Settings,
        value: &str,
        update: fn(Settings, bool) -> Settings,
    ) -> Result<Settings, String> {
        Ok(update(settings, Self::parse_bool(value)?))
    }

    fn parse_bool(value: &str) -> Result<bool, String> {
        match value {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err("setting value must be true or false".to_string()),
        }
    }

    fn parse_marker(value: &str) -> Marker {
        MarkerPreset::ALL
            .into_iter()
            .find(|preset| preset.as_text() == value)
            .map(Marker::preset)
            .unwrap_or_else(|| Marker::custom_text(value))
    }

    fn render_settings(settings: &Settings, path: &std::path::Path, forward_ssh: bool) -> String {
        format!(
            "Config: {}\n\
default-interface = {}\n\
allow-repo-writes = {}\n\
allow-real-container = {}\n\
allow-real-fetcher = {}\n\
navigation-mode = {}\n\
allow-network = {}\n\
preserve = {}\n\
verbose = {}\n\
interactive = {}\n\
all-workflows = {}\n\
failure-log-retention-hours = {}\n\
forward-ssh = {}\n\
marker = {}\n",
            path.display(),
            Self::interface_name(settings.default_interface()),
            settings.allow_repo_writes(),
            settings.allow_real_container(),
            settings.allow_real_fetcher(),
            settings.navigation_mode(),
            settings.allow_network(),
            settings.preserve(),
            settings.verbose(),
            settings.interactive(),
            settings.all_workflows(),
            settings.failure_log_retention_hours(),
            forward_ssh,
            settings.marker().value(),
        )
    }

    fn interface_name(mode: InterfaceMode) -> &'static str {
        match mode {
            InterfaceMode::Tui => "tui",
            InterfaceMode::Cli => "cli",
        }
    }
    async fn execute_command(
        &self,
        command: Command,
        terminal: &dyn Terminal,
        output: &mut String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match command {
            Command::Run(args) => self.execute_run(*args, terminal, output).await,
            Command::RunWorkflow(args) => self.execute_run_workflow(*args, terminal, output).await,
            Command::RunAction(args) => self.execute_run_action(*args, terminal, output).await,
            Command::ListWorkflows(args) => self.execute_list_workflows(*args, terminal, output),
            Command::ListActions(args) => self.execute_list_actions(*args, terminal, output),
            Command::Settings(settings) => {
                output.push_str(&self.execute_settings(settings)?);
                Ok(())
            }
            Command::Tui => self.run_tui().await,
            Command::Cli => {
                output.push_str(&CliParser::build_command().render_long_help().to_string());
                Ok(())
            }
        }
    }
    async fn execute_run_workflow(
        &self,
        args: super::run_workflow_args::RunWorkflowArgs,
        terminal: &dyn Terminal,
        output: &mut String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let args = args.with_settings(&self.settings);
        let (summary, success) = RunHandler::handle_direct(
            args,
            &*self.run_workflow_port,
            &*self.run_all_workflows_port,
            &*self.discover_run_inputs_port,
            &*self.list_workflows_port,
            terminal,
            DiagnosticStores::new(&self.failure_log_error_store, &self.failure_log_path_store),
        )
        .await?;
        output.push_str(&summary);
        if !success {
            print!("{output}");
            return Err("workflow failed; see the run summary for failed steps".into());
        }
        Ok(())
    }

    async fn execute_run_action(
        &self,
        args: super::run_action_args::RunActionArgs,
        terminal: &dyn Terminal,
        output: &mut String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let port = self
            .run_action_port
            .as_ref()
            .ok_or_else(|| std::io::Error::other("action execution is not configured"))?;
        let response = RunActionHandler::handle_with_preflight(
            &**port,
            &*self.step_text_codec,
            &*self.discover_run_inputs_port,
            args.action_ref().to_owned(),
            args.to_domain()?,
            args.repository_path().to_path_buf(),
            terminal,
        )
        .await?;
        let response = self.with_action_diagnostics_path(response);
        if !response.stdout().is_empty() {
            output.push_str(response.stdout());
        }
        if !response.stderr().is_empty() {
            output.push_str(response.stderr());
        }
        if let Some(path) = response.diagnostics_path() {
            output.push_str(&format!("\nRun diagnostics: {path}\n"));
        }
        if response.exit_code() != 0 {
            print!("{output}");
            return Err("action failed; see the action output for details".into());
        }
        Ok(())
    }
    fn with_action_diagnostics_path(
        &self,
        response: crate::application::dtos::responses::ExecuteActionResponse,
    ) -> crate::application::dtos::responses::ExecuteActionResponse {
        match self.failure_log_path_store.take_only() {
            Some(path) => response.with_diagnostics_path(path.display().to_string()),
            None => response,
        }
    }

    async fn execute_run(
        &self,
        args: super::run_args::RunArgs,
        terminal: &dyn Terminal,
        output: &mut String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let args = args.with_settings(&self.settings);
        if let Some(hours) = args.failure_log_retention_hours() {
            self.failure_log_retention_store.apply_hours(hours);
        }
        if args.interactive() {
            print!("{output}");
            output.clear();
        }
        let (summary, success) = RunHandler::handle_with_preflight_output_and_diagnostics(
            args,
            &*self.run_workflow_port,
            &*self.run_all_workflows_port,
            PreflightPorts::new(
                &*self.discover_run_inputs_port,
                &*self.list_workflows_port,
                terminal,
            ),
            DiagnosticStores::new(&self.failure_log_error_store, &self.failure_log_path_store),
        )
        .await?;
        output.push_str(&summary);
        if !success {
            print!("{output}");
            return Err("workflow failed; see the run summary for failed steps".into());
        }
        Ok(())
    }

    fn execute_list_workflows(
        &self,
        args: super::list_workflows_args::ListWorkflowsArgs,
        terminal: &dyn Terminal,
        output: &mut String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let response =
            ListWorkflowsHandler::handle(&*self.list_workflows_port, args.path().to_path_buf())?;
        let content = ListWorkflowsHandler::render(&response);
        output.push_str(
            &BoxComponent::new(
                ContentComponent::new("Workflows".to_string(), content),
                terminal,
            )
            .render(),
        );
        Ok(())
    }

    fn execute_list_actions(
        &self,
        args: super::list_actions_args::ListActionsArgs,
        terminal: &dyn Terminal,
        output: &mut String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let response =
            ListActionsHandler::handle(&*self.list_actions_port, args.path().to_path_buf())?;
        let content = ListActionsHandler::render(&response);
        output.push_str(
            &BoxComponent::new(
                ContentComponent::new("Actions".to_string(), content),
                terminal,
            )
            .render(),
        );
        Ok(())
    }
}
