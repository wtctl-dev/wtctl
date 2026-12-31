use std::fs::{File, OpenOptions};
use std::io;

use rustix::termios::{OptionalActions, Termios, tcgetattr, tcsetattr};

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
}
