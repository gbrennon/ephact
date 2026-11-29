use std::cell::RefCell;

use ephact::presentation::components::terminal::Terminal;

pub struct ScriptedTerminal {
    reads: RefCell<Vec<String>>,
    writes: RefCell<String>,
}

impl ScriptedTerminal {
    pub fn new(reads: Vec<&str>) -> Self {
        Self {
            reads: RefCell::new(reads.into_iter().map(str::to_string).rev().collect()),
            writes: RefCell::new(String::new()),
        }
    }

    pub fn written_text(&self) -> String {
        self.writes.borrow().clone()
    }
}

impl Terminal for ScriptedTerminal {
    fn dimensions(&self) -> (usize, usize) {
        (100, 40)
    }

    fn write_text(&self, text: &str) -> std::io::Result<()> {
        self.writes.borrow_mut().push_str(text);
        Ok(())
    }

    fn read_line(&self) -> std::io::Result<String> {
        Ok(self.reads.borrow_mut().pop().unwrap_or_default())
    }
}
