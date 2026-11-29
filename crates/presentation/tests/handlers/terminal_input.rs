use std::{cell::RefCell, io};

use ephact::presentation::components::terminal::Terminal;

pub struct TerminalInput {
    pub reads: RefCell<Vec<String>>,
}

impl Terminal for TerminalInput {
    fn dimensions(&self) -> (usize, usize) {
        (80, 24)
    }

    fn write_text(&self, _text: &str) -> io::Result<()> {
        Ok(())
    }

    fn read_line(&self) -> io::Result<String> {
        Ok(self.reads.borrow_mut().pop().unwrap_or_default())
    }
}
