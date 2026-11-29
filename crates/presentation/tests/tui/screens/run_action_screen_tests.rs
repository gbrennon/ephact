#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ephact::{
        application::dtos::responses::{RunInputDeclarationResponse, RunInputSourceResponse},
        presentation::tui::{
            components::{Renderable, ScreenFrame},
            screens::RunActionScreen,
        },
    };
    use ratatui::{Terminal, backend::TestBackend};

    fn rendered_text(screen: &RunActionScreen) -> String {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("test terminal");

        terminal
            .draw(|frame| {
                let area = ScreenFrame.render(frame, frame.area(), "test quote");
                screen.render(frame, area);
            })
            .expect("render screen");

        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn action_picker_renders_and_navigates_runnable_actions() {
        let mut screen = RunActionScreen::picker(vec![
            "actions/checkout@v4".to_owned(),
            "docker://node:20".to_owned(),
        ]);

        assert_eq!(screen.selected_action(), "actions/checkout@v4");
        screen.select_next();

        assert_eq!(screen.selected_action(), "docker://node:20");
        let text = rendered_text(&screen);
        assert!(text.contains("Run Action"));
        assert!(text.contains("actions/checkout@v4"));
        assert!(text.contains("docker://node:20"));
    }

    #[test]
    fn action_screen_prefills_declared_defaults() {
        let mut screen = RunActionScreen::new("./.github/actions/demo".to_owned());
        screen.begin_configuration(vec![RunInputDeclarationResponse::new(
            "greeting".to_owned(),
            RunInputSourceResponse::Action("./.github/actions/demo".to_owned()),
            None,
            false,
            Some("hello".to_owned()),
        )]);

        assert!(rendered_text(&screen).contains("Input: greeting = hello"));
    }

    #[test]
    fn action_screen_rejects_missing_required_input() {
        let mut screen = RunActionScreen::new("./.github/actions/demo".to_owned());
        screen.begin_configuration(vec![RunInputDeclarationResponse::new(
            "token".to_owned(),
            RunInputSourceResponse::Action("./.github/actions/demo".to_owned()),
            None,
            true,
            None,
        )]);

        screen.handle_configuration_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        screen.handle_configuration_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));

        assert!(rendered_text(&screen).contains("Error: token is required"));

        assert_eq!(
            screen.handle_configuration_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            ephact::presentation::tui::components::ConfigurationAction::Continue
        );
        assert!(rendered_text(&screen).contains("Input: token (required)"));
    }

    #[test]
    fn action_screen_renders_status_and_scrollable_details() {
        let mut screen = RunActionScreen::new("./.github/actions/demo".to_owned());
        screen.record_outcome(
            ephact::application::dtos::responses::ExecuteActionResponse::builder()
                .exit_code(2)
                .stdout("output".to_owned())
                .stderr("failure log".to_owned())
                .build()
                .with_diagnostics_path("/tmp/ephact/failure.log".to_owned()),
        );

        assert!(rendered_text(&screen).contains("Status: FAILED"));
        assert!(rendered_text(&screen).contains("Exit code: 2"));
        screen.open_details();
        let details = rendered_text(&screen);
        assert!(details.contains("stdout:"));
        assert!(details.contains("failure log"));
        assert!(details.contains("Run diagnostics: /tmp/ephact/failure.log"));
        assert!(details.contains("/tmp/ephact/failure.log"));
    }

    #[test]
    fn action_screen_renders_success_diagnostics_path() {
        let mut screen = RunActionScreen::new("./.github/actions/demo".to_owned());
        screen.record_outcome(
            ephact::application::dtos::responses::ExecuteActionResponse::note("output".to_owned())
                .with_diagnostics_path("/tmp/ephact/success.log".to_owned()),
        );

        let text = rendered_text(&screen);

        assert!(text.contains("Run diagnostics: /tmp/ephact/success.log"));
    }

    #[test]
    fn action_screen_wraps_long_diagnostics_path_in_result_and_details() {
        let path = "/home/gbrennon/.cache/agent-runtime-scratch/ephact/forgejo-local-action/failure-run-636132-1795853466994318018.log";
        let mut screen = RunActionScreen::new("./.forgejo/actions/demo".to_owned());
        screen.record_outcome(
            ephact::application::dtos::responses::ExecuteActionResponse::note("output".to_owned())
                .with_diagnostics_path(path.to_owned()),
        );

        let result = rendered_text(&screen);
        assert!(result.contains("failure-run-636132-1795853466994318018.log"));

        screen.open_details();
        let details = rendered_text(&screen);
        assert!(details.contains("failure-run-636132-1795853466994318018.log"));
    }
}
