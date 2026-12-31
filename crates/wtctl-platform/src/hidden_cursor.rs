use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::signals::EndSignals;
use crate::terminal::Terminal;

/// The terminal while a list is drawn on it, which hides the cursor and changes how keys
/// are read. When this goes, the terminal is as it was before.
#[derive(Debug)]
pub struct HiddenCursor {
    terminal: Arc<Terminal>,
    is_interrupted: Arc<AtomicBool>,
    is_closed: Arc<AtomicBool>,
}

const SHOW: &str = "\x1b[?25h";

/// How long what draws the list has to change the terminal for the last time. It does so
/// before it waits for a key, and may have been about to when the signal came. Only more
/// keys make it do so again.
const LAST_CHANGE: Duration = Duration::from_millis(50);

impl HiddenCursor {
    /// Call it in the async runtime, before the list is drawn. From then on, a signal that
    /// ends this process, such as that of Ctrl-C, sets the terminal back first.
    pub fn open() -> io::Result<Self> {
        let terminal = Arc::new(Terminal::open()?);
        let mut signals = EndSignals::new()?;
        let cursor = Self {
            terminal: Arc::clone(&terminal),
            is_interrupted: EndSignals::arrival()?,
            is_closed: Arc::default(),
        };

        let is_closed = Arc::clone(&cursor.is_closed);
        // It is never stopped, because nothing else ends this process on a signal now.
        tokio::spawn(async move {
            let first = signals.received().await;
            let time = if is_closed.load(Ordering::SeqCst) {
                Duration::ZERO
            } else {
                LAST_CHANGE
            };
            let last = signals.last_within(time, first);
            let caught = terminal.restore_around(last).await;
            terminal.show_cursor();
            caught.end_process();
        });
        Ok(cursor)
    }

    /// Call it as soon as the list is closed. Returns whether a signal is about to end this
    /// process, and then nothing that was chosen counts. One that comes later ends it at once.
    #[must_use]
    pub fn close(self) -> bool {
        // In the other order, a signal in between would be seen by nobody.
        self.is_closed.store(true, Ordering::SeqCst);
        let is_interrupted = self.is_interrupted.load(Ordering::SeqCst);
        if is_interrupted {
            // The interrupt that was added to the signal may have arrived first.
            self.is_closed.store(false, Ordering::SeqCst);
        }
        is_interrupted
    }
}

impl Drop for HiddenCursor {
    fn drop(&mut self) {
        self.terminal.restore();
        self.terminal.show_cursor();
    }
}

impl Terminal {
    /// Sets the terminal back before and after `pause`, in which another thread may still
    /// change it.
    async fn restore_around<T>(&self, pause: impl Future<Output = T>) -> T {
        self.restore();
        let result = pause.await;
        self.restore();
        result
    }

    fn show_cursor(&self) {
        let _ = (&self.file).write_all(SHOW.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use rustix::fs::{Mode, OFlags, open};
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};

    use super::*;

    #[tokio::test]
    async fn a_list_that_still_changes_the_terminal_does_not_have_the_last_word() {
        let person = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&person).unwrap();
        unlockpt(&person).unwrap();
        let name = ptsname(&person, Vec::new()).unwrap();
        let file = File::from(open(&name, OFlags::RDWR | OFlags::NOCTTY, Mode::empty()).unwrap());
        let before = tcgetattr(&file).unwrap();
        let terminal = Terminal { file, before };

        let list = async {
            let mut hidden = terminal.before.clone();
            hidden.local_modes -= LocalModes::ECHO | LocalModes::ICANON;
            tcsetattr(&terminal.file, OptionalActions::Now, &hidden).unwrap();
        };
        terminal.restore_around(list).await;

        let modes = tcgetattr(&terminal.file).unwrap().local_modes;
        assert!(modes.contains(LocalModes::ECHO | LocalModes::ICANON));
    }
}
