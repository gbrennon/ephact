#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use ephact::presentation::cli::{CliParser, InputParser};

    #[test]
    fn parse_key_value_with_equals() {
        let parsed = InputParser::parse_key_value("KEY=value").unwrap();
        assert_eq!(parsed.0, "KEY");
        assert_eq!(parsed.1, "value");
    }

    #[test]
    fn parse_key_value_missing_equals() {
        let err = InputParser::parse_key_value("no_equals").unwrap_err();
        assert!(err.contains("KEY=VALUE"));
    }

    #[test]
    fn to_domain_defaults() {
        let args = CliParser::parse_run_test_args(&[]);
        let (_config, repo) = args.to_domain().unwrap();
        assert!(!repo.name().as_str().is_empty());
    }

    #[test]
    fn to_domain_leaves_event_unspecified_without_an_explicit_value() {
        let args = CliParser::parse_run_test_args(&[]);
        let (config, _repo) = args.to_domain().unwrap();

        assert!(config.event().is_none());
    }

    #[test]
    fn to_domain_with_workflow() {
        let args = CliParser::parse_run_test_args(&["--workflow", "ci.yml"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(config.workflow().unwrap().as_str(), "ci.yml");
    }

    #[test]
    fn to_domain_with_workflow_directory() {
        let args = CliParser::parse_run_test_args(&["--workflow-dir", ".gitlab/workflows"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(
            config.workflow_directory().unwrap(),
            std::path::Path::new(".gitlab/workflows")
        );
    }

    #[test]
    fn to_domain_with_job() {
        let args = CliParser::parse_run_test_args(&["--job", "test"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(config.job().unwrap().as_str(), "test");
    }

    #[test]
    fn to_domain_with_event() {
        let args = CliParser::parse_run_test_args(&["--event", "push"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(config.event().unwrap().as_str(), "push");
    }
    #[test]
    fn to_domain_with_event_path() {
        let args = CliParser::parse_run_test_args(&["--event-path", "fixtures/pull_request.json"]);
        let (config, _repo) = args.to_domain().unwrap();

        assert_eq!(
            config.event_path().unwrap().as_path().to_str().unwrap(),
            "fixtures/pull_request.json"
        );
    }

    #[test]
    fn to_domain_with_inputs() {
        let args =
            CliParser::parse_run_test_args(&["--input", "VAR1=val1", "--input", "VAR2=val2"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(config.inputs().len(), 2);
    }

    #[test]
    fn to_domain_with_secrets() {
        let args =
            CliParser::parse_run_test_args(&["--secret", "TOKEN=abc123", "--secret", "PASS=xyz"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(config.secrets().len(), 2);
    }

    #[test]
    fn to_domain_defaults_allow_flags_to_disabled() {
        let args = CliParser::parse_run_test_args(&[]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(!config.allow_real_container());
        assert!(!config.allow_real_fetcher());
        assert!(!config.allow_network());
    }
    #[test]
    fn to_domain_defaults_repository_writes_to_disabled() {
        let args = CliParser::parse_run_test_args(&[]);
        let (config, _repo) = args.to_domain().unwrap();

        assert!(!config.allow_repo_writes());
    }

    #[test]
    fn to_domain_accepts_repository_writes_flag() {
        let args = CliParser::parse_run_test_args(&["--allow-repo-writes"]);
        let (config, _repo) = args.to_domain().unwrap();

        assert!(config.allow_repo_writes());
    }

    #[test]
    fn to_domain_with_allow_real_container() {
        let args = CliParser::parse_run_test_args(&["--allow-real-container"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(config.allow_real_container());
    }

    #[test]
    fn to_domain_with_allow_real_fetcher() {
        let args = CliParser::parse_run_test_args(&["--allow-real-fetcher"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(config.allow_real_fetcher());
    }

    #[test]
    fn to_domain_with_allow_network() {
        let args = CliParser::parse_run_test_args(&["--allow-network"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(config.allow_network());
    }

    #[test]
    fn to_domain_with_allow_flags_alongside_workflow_and_event() {
        let args = CliParser::parse_run_test_args(&[
            "--allow-real-container",
            "--allow-real-fetcher",
            "--workflow",
            "ci.yml",
            "--event",
            "pull_request",
        ]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(config.allow_real_container());
        assert!(config.allow_real_fetcher());
        assert_eq!(config.workflow().unwrap().as_str(), "ci.yml");
        assert_eq!(config.event().unwrap().as_str(), "pull_request");
    }

    #[test]
    fn to_domain_keeps_secret_name_and_value() {
        let args = CliParser::parse_run_test_args(&["--secret", "TOKEN=abc123"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert_eq!(config.secrets()[0].name(), "TOKEN");
        assert_eq!(config.secrets()[0].value(), "abc123");
    }

    #[test]
    fn parse_secret_reads_value_from_environment_when_omitted() {
        let variable = "CARGO_MANIFEST_DIR";
        let (name, value) = InputParser::parse_secret(variable).unwrap();

        assert_eq!(name, variable);
        assert_eq!(
            value,
            std::env::var(variable).expect("Cargo sets the manifest directory")
        );
    }

    #[test]
    fn parse_secret_errors_when_no_value_is_available() {
        let err = InputParser::parse_secret("EPHEMERAL_ACT_ABSENT_SECRET").unwrap_err();
        assert!(err.contains("no value"), "{err}");
    }

    #[test]
    fn to_domain_with_all_workflows() {
        let args = CliParser::parse_run_test_args(&["--all-workflows"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(config.all_workflows());
    }

    #[test]
    fn to_domain_without_a_named_workflow_defaults_to_running_all_workflows() {
        let args = CliParser::parse_run_test_args(&[]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(config.all_workflows());
    }

    #[test]
    fn to_domain_with_a_named_workflow_runs_only_that_workflow() {
        let args = CliParser::parse_run_test_args(&["--workflow", "ci.yml"]);
        let (config, _repo) = args.to_domain().unwrap();
        assert!(!config.all_workflows());
    }

    #[test]
    fn verbose_defaults_to_false() {
        let args = CliParser::parse_run_test_args(&[]);
        assert!(!args.verbose());
    }

    #[test]
    fn verbose_flag_is_reported() {
        let args = CliParser::parse_run_test_args(&["--verbose"]);
        assert!(args.verbose());
    }

    #[test]
    fn parses_failure_log_retention_hours_override() {
        let args = CliParser::parse_run_test_args(&["--failure-log-retention-hours", "72"]);

        assert_eq!(args.failure_log_retention_hours(), Some(72));
    }

    #[test]
    fn interactive_flag_is_reported() {
        let args = CliParser::parse_run_test_args(&["--interactive"]);

        assert!(args.interactive());
    }

    #[test]
    fn parse_input_source_keeps_literal_values() {
        let (key, source) = InputParser::parse_input_source("environment=staging").unwrap();

        assert_eq!(key, "environment");
        assert_eq!(source.resolve().unwrap(), "staging");
    }

    #[test]
    fn parse_input_source_reads_env_prefixed_values_from_environment() {
        let variable = "CARGO_MANIFEST_DIR";
        let (key, source) =
            InputParser::parse_input_source("environment=env:CARGO_MANIFEST_DIR").unwrap();

        assert_eq!(key, "environment");
        assert_eq!(
            source.resolve().unwrap(),
            std::env::var(variable).expect("Cargo sets the manifest directory")
        );
    }

    #[test]
    fn verbose_flag_is_detected_by_clap() {
        let arguments = vec![
            OsString::from("ephact"),
            OsString::from("run"),
            OsString::from("--verbose"),
        ];
        let parser = CliParser::try_parse_invocation_from(&arguments).unwrap();

        assert!(parser.is_verbose_requested());
    }
}
