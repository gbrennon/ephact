use ephact::presentation::components::terminal::Terminal;

pub struct RejectingReadTerminal;

impl Terminal for RejectingReadTerminal {
    fn dimensions(&self) -> (usize, usize) {
        (100, 40)
    }

    fn write_text(&self, _text: &str) -> std::io::Result<()> {
        Ok(())
    }

    fn read_line(&self) -> std::io::Result<String> {
        Err(std::io::Error::other("stdin should not be read"))
    }
}
