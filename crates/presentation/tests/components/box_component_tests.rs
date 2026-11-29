mod tests {
    use ephact::presentation::components::{box_component::BoxComponent, terminal::Terminal};

    struct FakeTerminal;

    impl Terminal for FakeTerminal {
        fn dimensions(&self) -> (usize, usize) {
            (30, 12)
        }

        fn write_text(&self, _text: &str) -> std::io::Result<()> {
            Ok(())
        }

        fn read_line(&self) -> std::io::Result<String> {
            Ok(String::new())
        }
    }

    #[test]
    fn centered_component_centers_box_and_content_in_terminal() {
        let rendered = BoxComponent::centered(|| "Title".to_owned(), &FakeTerminal).render();
        let lines = rendered.lines().collect::<Vec<_>>();

        assert!(lines.iter().all(|line| line.len() == 30));
        assert_eq!(lines[0], "    +-------------------+     ");
        assert!(lines.contains(&"    |       Title       |     "));
    }

    #[test]
    fn wraps_long_diagnostics_path_without_discarding_characters() {
        let path = "/tmp/ephact/diagnostics/success.log";

        let rendered =
            BoxComponent::new(|| format!("Run diagnostics: {path}"), &FakeTerminal).render();

        let content = rendered
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                line.strip_prefix("| ")
                    .and_then(|line| line.strip_suffix(" |"))
                    .map(str::trim_end)
            })
            .collect::<String>();

        assert_eq!(
            content.replace("diagnostics:/", "diagnostics: /"),
            format!("Run diagnostics: {path}")
        );
    }
}
