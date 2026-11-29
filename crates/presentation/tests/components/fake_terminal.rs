use ephact::presentation::components::terminal::Terminal;

pub struct FakeTerminal;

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
