use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::sync::Arc;

use rustix::termios::{OptionalActions, Termios, tcgetattr, tcsetattr};

use crate::signals::EndSignals;

/// The terminal that this process was started from, and how it was set.
#[derive(Debug)]
pub(crate) struct Terminal {
    pub(crate) file: File,
    pub(crate) before: Termios,
}

impl Terminal {
    pub(crate) fn open() -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
        let before = tcgetattr(&file)?;
        Ok(Self { file, before })
    }

    pub(crate) fn restore(&self) {
        // What is still to be read goes, so that no shell runs it.
        let _ = tcsetattr(&self.file, OptionalActions::Flush, &self.before);
    }

    /// From now on, a signal that ends this process sets the terminal back first, and
    /// writes `last` to it. Call it in the async runtime.
    pub(crate) fn restore_on(self: &Arc<Self>, mut signals: EndSignals, last: &'static str) {
        // It is never stopped, because nothing else ends this process on a signal now.
        let terminal = Arc::clone(self);
        tokio::spawn(async move {
            let caught = signals.received().await;
            terminal.restore();
            let _ = (&terminal.file).write_all(last.as_bytes());
            caught.end_process();
        });
    }
}
