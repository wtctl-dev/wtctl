use std::io::{self, Write};
use std::sync::Arc;

use crate::signals::EndSignals;
use crate::terminal::Terminal;

/// The terminal while a list is drawn on it, which hides the cursor and changes how keys
/// are read. When this goes, the terminal is as it was before.
#[derive(Debug)]
pub struct HiddenCursor {
    terminal: Arc<Terminal>,
}

const SHOW: &str = "\x1b[?25h";

impl HiddenCursor {
    /// Call it in the async runtime, before the list is drawn. From then on, a signal that
    /// ends this process, such as that of Ctrl-C, sets the terminal back first.
    pub fn open() -> io::Result<Self> {
        let terminal = Arc::new(Terminal::open()?);
        terminal.restore_on(EndSignals::new()?, SHOW);
        Ok(Self { terminal })
    }
}

impl Drop for HiddenCursor {
    fn drop(&mut self) {
        self.terminal.restore();
        let _ = (&self.terminal.file).write_all(SHOW.as_bytes());
    }
}
