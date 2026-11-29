#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        path::{Path, PathBuf},
    };

    use ephact::{
        application::{
            dtos::requests::ExecuteJobRequest,
            ports::inbound::execute_job_port::ExecuteJobPort,
            services::{ExecuteJobDependencies, ExecuteJobService},
        },
        domain::{aggregates::Workflow, value_objects::EvaluationContext},
        infrastructure::{
            jobs::RunnerEnvironmentAdapter,
            steps::{
                build_step_context_service::BuildStepContextService,
                fragment_network_command_classifier::FragmentNetworkCommandClassifier,
                prefix_step_path_service::PrefixStepPathService,
                summarize_step_service::SummarizeStepService,
            },
            workflows::actions::WorkflowYaml,
        },
    };

    use crate::common::fakes::{
        fake_command_bus::FakeCommandBus, fake_event_bus::FakeEventBus,
        fake_job_container_preparer_port::FakeJobContainerPreparerPort,
        fake_step_exports_reader_port::FakeStepExportsReaderPort,
    };

    fn workflow(yaml: &str) -> Workflow {
        serde_yaml::from_str::<WorkflowYaml>(yaml)
            .unwrap()
            .into_domain()
    }

    fn service(
        preparer: FakeJobContainerPreparerPort,
        command_bus: FakeCommandBus,
        exports: FakeStepExportsReaderPort,
    ) -> ExecuteJobService {
        service_with_event_bus(preparer, command_bus, exports, FakeEventBus::new())
    }

    fn service_with_event_bus(
        preparer: FakeJobContainerPreparerPort,
        command_bus: FakeCommandBus,
        exports: FakeStepExportsReaderPort,
        event_bus: FakeEventBus,
    ) -> ExecuteJobService {
        ExecuteJobService::new(ExecuteJobDependencies::new(
            Box::new(RunnerEnvironmentAdapter::new()),
            Box::new(preparer),
            Box::new(FragmentNetworkCommandClassifier::new()),
            (
                Box::new(PrefixStepPathService::new()),
                Box::new(BuildStepContextService::new()),
                Box::new(SummarizeStepService::new()),
                Box::new(exports),
            ),
            (Box::new(command_bus), Box::new(event_bus)),
        ))
    }

    fn single_job_workflow(steps: &str) -> Workflow {
        workflow(&format!(
            "name: Ci\non: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n{steps}"
        ))
    }

    #[test]
    fn execute_summarizes_a_single_run_step_and_reports_the_job_successful() {
        let wf = single_job_workflow("      - run: echo hi\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            FakeCommandBus::new(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        assert_eq!(execution.job_summary().steps().len(), 1);
        assert!(execution.job_summary().success());
        assert_eq!(execution.container_name(), "job-container");
    }

    #[test]
    fn network_step_is_skipped_without_failing_the_job() {
        let wf = single_job_workflow("      - run: git clone https://example.com/repository\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let step = &execution.job_summary().steps()[0];
        assert!(execution.job_summary().success());
        assert!(step.is_skipped());
        assert_eq!(
            step.skip_reason(),
            Some("network access is disabled; the step would send an HTTP request")
        );
        assert!(command_bus.dispatched_steps.lock().is_empty());
    }

    #[test]
    fn read_only_http_step_runs_without_explicit_network_access() {
        let wf = single_job_workflow("      - run: curl https://example.com\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let step = &execution.job_summary().steps()[0];
        assert!(execution.job_summary().success());
        assert!(!step.is_skipped());
        assert_eq!(command_bus.dispatched_steps.lock().len(), 1);
    }

    #[test]
    fn network_step_runs_when_network_access_is_allowed() {
        let wf = single_job_workflow("      - run: curl https://example.com\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            )
            .with_allow_network(true),
            run,
            &wf,
        )
        .unwrap();

        assert!(!execution.job_summary().steps()[0].is_skipped());
        assert_eq!(command_bus.dispatched_steps.lock().len(), 1);
    }

    #[test]
    fn package_manager_step_runs_without_explicit_network_access() {
        let wf = single_job_workflow("      - run: npm install\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        assert!(!execution.job_summary().steps()[0].is_skipped());
        assert_eq!(command_bus.dispatched_steps.lock().len(), 1);
    }

    #[test]
    fn remote_mutation_is_skipped_even_with_network_access() {
        let wf = single_job_workflow("      - run: git push origin main\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            )
            .with_allow_network(true),
            run,
            &wf,
        )
        .unwrap();

        let step = &execution.job_summary().steps()[0];
        assert!(step.is_skipped());
        assert_eq!(
            step.skip_reason(),
            Some("network operation blocked; the step would modify a remote environment")
        );
        assert!(command_bus.dispatched_steps.lock().is_empty());
    }

    #[test]
    fn execute_publishes_one_step_command_per_step_with_the_prepared_container() {
        let wf = single_job_workflow("      - run: one\n      - run: two\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let dispatched = command_bus.dispatched_steps.lock();
        assert_eq!(dispatched.len(), 2);
        assert_eq!(dispatched[0].repo_path(), Path::new("/repo"));
    }

    #[test]
    fn execute_skips_later_steps_after_the_first_failure() {
        let wf = single_job_workflow("      - run: exit 1\n      - run: echo after\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new().queueing_step_exit_codes(vec![1, 0]);

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        assert!(!execution.job_summary().success());
        assert_eq!(execution.job_summary().steps().len(), 2);
        assert_eq!(command_bus.dispatched_steps.lock().len(), 1);
        assert!(!execution.job_summary().steps()[0].is_skipped());
        assert_eq!(execution.job_summary().steps()[0].exit_code(), Some(1));
        assert!(execution.job_summary().steps()[1].is_skipped());
        assert_eq!(execution.job_summary().steps()[1].exit_code(), None);
        assert_eq!(
            execution.job_summary().steps()[1].skip_reason(),
            Some("previous step failed")
        );
    }

    #[test]
    fn execute_continues_after_a_failure_when_the_job_allows_it() {
        let wf = single_job_workflow(
            "      - run: exit 1\n        continue-on-error: true\n      - run: echo after\n",
        );
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new().queueing_step_exit_codes(vec![1, 0]);

        let execution = service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        assert!(execution.job_summary().success());
        assert_eq!(command_bus.dispatched_steps.lock().len(), 2);
        assert!(!execution.job_summary().steps()[1].is_skipped());
    }

    #[test]
    fn execute_passes_the_workflow_and_job_environment_to_every_step() {
        let wf = workflow(
            "name: Ci\non: push\nenv:\n  MODE: workflow\njobs:\n  build:\n    runs-on: ubuntu-latest\n    env:\n      SCOPE: job\n    steps:\n      - run: echo hi\n",
        );
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();

        service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let environments = command_bus.dispatched_step_environments();
        let env = &environments[0];
        assert_eq!(env.get("MODE").map(String::as_str), Some("workflow"));
        assert_eq!(env.get("SCOPE").map(String::as_str), Some("job"));
        assert_eq!(
            env.get("GITHUB_WORKSPACE").map(String::as_str),
            Some("/workspace")
        );
    }

    #[test]
    fn execute_reads_the_exports_once_per_step() {
        let wf = single_job_workflow("      - run: one\n      - run: two\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let exports = FakeStepExportsReaderPort::new();

        service(
            FakeJobContainerPreparerPort::named("job-container"),
            FakeCommandBus::new(),
            exports.clone(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        assert_eq!(exports.calls(), 2);
    }

    #[test]
    fn execute_carries_exported_path_additions_and_env_into_the_next_step() {
        let wf = single_job_workflow("      - run: one\n      - run: two\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let exported_env = HashMap::from([("EXPORTED".to_string(), "yes".to_string())]);
        let exports =
            FakeStepExportsReaderPort::queueing(vec![(vec!["/opt/bin".to_string()], exported_env)]);
        let command_bus = FakeCommandBus::new();

        service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            exports,
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let environments = command_bus.dispatched_step_environments();
        let second = &environments[1];
        assert_eq!(second.get("EXPORTED").map(String::as_str), Some("yes"));
        assert!(
            second.get("PATH").unwrap().starts_with("/opt/bin:"),
            "{:?}",
            second.get("PATH")
        );
    }

    #[test]
    fn execute_propagates_a_container_preparation_failure() {
        let wf = single_job_workflow("      - run: echo hi\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];

        let Err(error) = service(
            FakeJobContainerPreparerPort::failing("no runtime"),
            FakeCommandBus::new(),
            FakeStepExportsReaderPort::new(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        ) else {
            panic!("a failing container preparation should fail the job");
        };

        assert_eq!(error.to_string(), "no runtime");
    }

    #[test]
    fn execute_announces_the_same_step_label_as_the_summary() {
        let wf = single_job_workflow("      - run: cargo test\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let event_bus = FakeEventBus::new();

        let execution = service_with_event_bus(
            FakeJobContainerPreparerPort::named("job-container"),
            FakeCommandBus::new(),
            FakeStepExportsReaderPort::new(),
            event_bus.clone(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let events = event_bus.events();
        let payload = events
            .iter()
            .find_map(|event| match event {
                ephact::domain::messages::events::Event::StepStarted(payload) => Some(payload),
                _ => None,
            })
            .expect("a step start should be announced");

        assert_eq!(
            payload.step_name(),
            execution.job_summary().steps()[0].name()
        );
    }

    #[test]
    fn execute_reports_the_source_filename_in_step_progress_events() {
        let wf = workflow(
            "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
        )
        .with_file("ci.yml");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let event_bus = FakeEventBus::new();

        service_with_event_bus(
            FakeJobContainerPreparerPort::named("job-container"),
            FakeCommandBus::new(),
            FakeStepExportsReaderPort::new(),
            event_bus.clone(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let events = event_bus.events();
        let started = events.iter().find_map(|event| match event {
            ephact::domain::messages::events::Event::StepStarted(payload) => Some(payload),
            _ => None,
        });
        assert_eq!(started.unwrap().workflow_name(), "ci.yml");
        let finished = events.iter().find_map(|event| match event {
            ephact::domain::messages::events::Event::StepFinished(payload) => Some(payload),
            _ => None,
        });
        assert_eq!(finished.unwrap().workflow_name(), "ci.yml");
    }

    #[test]
    fn execute_announces_the_prepared_container_as_started_for_the_run() {
        let wf = single_job_workflow("      - run: echo hi\n");
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let event_bus = FakeEventBus::new();

        service_with_event_bus(
            FakeJobContainerPreparerPort::named("job-container"),
            FakeCommandBus::new(),
            FakeStepExportsReaderPort::new(),
            event_bus.clone(),
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let events = event_bus.events();
        let started = events.iter().find_map(|event| match event {
            ephact::domain::messages::events::Event::ContainerStarted(payload) => Some(payload),
            _ => None,
        });

        let started = started.expect("the prepared container should be announced as started");
        assert_eq!(started.run_id(), "test-run");
        assert_eq!(started.container_name(), "job-container");
    }

    #[test]
    fn execute_passes_step_outputs_to_later_step_context() {
        let wf = single_job_workflow(
            "      - id: produce\n        run: echo produce\n      - run: echo ${{ steps.produce.outputs.artifact }}\n",
        );
        let plan = wf.plan().unwrap();
        let run = &plan.stages()[0].runs()[0];
        let command_bus = FakeCommandBus::new();
        let outputs = HashMap::from([("artifact".to_owned(), "ready".to_owned())]);
        let exports = FakeStepExportsReaderPort::queueing_with_outputs(vec![(
            Vec::new(),
            HashMap::new(),
            outputs,
        )]);

        service(
            FakeJobContainerPreparerPort::named("job-container"),
            command_bus.clone(),
            exports,
        )
        .execute(
            ExecuteJobRequest::new(
                PathBuf::from("/repo"),
                EvaluationContext::new(),
                "test-run".to_owned(),
                false,
            ),
            run,
            &wf,
        )
        .unwrap();

        let dispatched = command_bus.dispatched_steps.lock();
        assert_eq!(
            dispatched[1]
                .context()
                .get("steps")
                .and_then(|steps| steps.property("produce"))
                .and_then(|step| step.property("outputs"))
                .and_then(|outputs| outputs.property("artifact"))
                .and_then(ephact::domain::value_objects::ContextValue::as_text),
            Some("ready"),
        );
    }
}
