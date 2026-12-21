use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rustix::io::ioctl_fionread;
use rustix::termios::{
    LocalModes, OptionalActions, QueueSelector, SpecialCodeIndex, SpecialCodes, Termios, tcflush,
    tcgetattr, tcsetattr,
};

use crate::signals::EndSignals;

/// The terminal that this process was started from, which shows nothing of what is
/// typed for as long as this exists.
///
/// It is not standard input or output, so that what is asked never mixes with what
/// a program prints.
#[derive(Debug)]
pub struct HiddenInput {
    terminal: Arc<Terminal>,
}

#[derive(Debug)]
struct Terminal {
    file: File,
    /// How the terminal was set.
    before: Termios,
}

/// Why there is no answer to a question. It does not hold what was typed.
#[derive(Debug, thiserror::Error)]
pub enum AskError {
    #[error(transparent)]
    Terminal(#[from] io::Error),
    #[error("it has several lines")]
    SeveralLines,
    #[error("it holds a control character, such as that of Tab or an arrow key")]
    ControlCharacter,
}

impl HiddenInput {
    /// Call it in the async runtime. From then on, a signal that ends this process,
    /// such as that of Ctrl-C, sets the terminal back first.
    pub fn open() -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
        let before = tcgetattr(&file)?;
        let mut hidden = before.clone();
        // A terminal that waits for whole lines cuts a long one without a word: macOS
        // after 1,024 bytes, and Linux after 4,096. `IEXTEN` is for more keys with a
        // meaning, some of which macOS would take out of the text.
        hidden.local_modes -= LocalModes::ECHO | LocalModes::ICANON | LocalModes::IEXTEN;
        // Whoever is suspended leaves the terminal to the shell as it is.
        hidden.special_codes[SpecialCodeIndex::VSUSP] = NO_KEY;
        // A read waits for one byte, and for no time after it.
        hidden.special_codes[SpecialCodeIndex::VMIN] = 1;
        hidden.special_codes[SpecialCodeIndex::VTIME] = 0;

        // They are caught before there is anything to set back.
        let mut signals = EndSignals::new()?;
        let input = Self {
            terminal: Arc::new(Terminal { file, before }),
        };
        tcsetattr(&input.terminal.file, OptionalActions::Flush, &hidden)?;
        // It is never stopped, because nothing else ends this process on a signal now.
        let terminal = Arc::clone(&input.terminal);
        tokio::spawn(async move {
            let caught = signals.received().await;
            terminal.restore();
            // The line of the question has no end yet.
            let _ = (&terminal.file).write_all(b"\n");
            caught.end_process();
        });
        Ok(input)
    }

    /// Asks for one line, and returns it without its end. It blocks until the line
    /// is there.
    pub fn ask(&mut self, question: &str) -> Result<Vec<u8>, AskError> {
        let mut terminal = &self.terminal.file;
        // What was typed before the question is no answer to it.
        tcflush(terminal, QueueSelector::IFlush).map_err(io::Error::from)?;
        terminal.write_all(question.as_bytes())?;
        let line = self.terminal.line();
        // The end of the line was not shown either.
        terminal.write_all(b"\n")?;
        line
    }
}

impl Drop for HiddenInput {
    fn drop(&mut self) {
        self.terminal.restore();
    }
}

impl Terminal {
    fn line(&self) -> Result<Vec<u8>, AskError> {
        let mut line = Vec::new();
        let mut chunk = [0; 1024];
        loop {
            let count = self.read(&mut chunk)?;
            for (index, &byte) in chunk[..count].iter().enumerate() {
                match Key::of(byte, &self.before.special_codes) {
                    Key::End => {
                        return if self.has_more_text(&chunk[index + 1..count])? {
                            Err(AskError::SeveralLines)
                        } else if line.iter().any(u8::is_ascii_control) {
                            Err(AskError::ControlCharacter)
                        } else {
                            Ok(line)
                        };
                    }
                    Key::Erase => erase_character(&mut line),
                    Key::EraseWord => erase_word(&mut line),
                    Key::EraseLine => line.clear(),
                    Key::Suspend => {}
                    Key::Text => line.push(byte),
                }
            }
        }
    }

    /// Whether anything but line breaks follows the end of a line, as it does in a
    /// pasted text of several lines. It takes all of that from the terminal, so that
    /// nothing else gets it as input.
    fn has_more_text(&self, rest: &[u8]) -> io::Result<bool> {
        let is_text = |bytes: &[u8]| bytes.iter().any(|byte| !matches!(byte, b'\n' | b'\r'));
        let mut found = is_text(rest);
        let mut chunk = [0; 1024];
        loop {
            // A long text arrives in parts.
            thread::park_timeout(Duration::from_millis(100));
            if ioctl_fionread(&self.file)? == 0 {
                return Ok(found);
            }
            let count = self.read(&mut chunk)?;
            found |= is_text(&chunk[..count]);
        }
    }

    fn read(&self, chunk: &mut [u8]) -> io::Result<usize> {
        match (&self.file).read(chunk)? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            count => Ok(count),
        }
    }

    fn restore(&self) {
        // What is still to be read goes, so that no shell runs it.
        let _ = tcsetattr(&self.file, OptionalActions::Flush, &self.before);
    }
}

/// What a byte from the terminal stands for. A terminal that does not wait for whole
/// lines leaves these keys to its reader.
enum Key {
    End,
    Erase,
    EraseWord,
    EraseLine,
    Suspend,
    Text,
}

/// The code of a key that the terminal does not have.
const NO_KEY: u8 = if cfg!(target_os = "macos") { 0xff } else { 0 };
const BACKSPACE: u8 = 0x08;
const DELETE: u8 = 0x7f;

impl Key {
    fn of(byte: u8, codes: &SpecialCodes) -> Self {
        let is = |key| byte != NO_KEY && byte == codes[key];
        if matches!(byte, b'\n' | b'\r') || is(SpecialCodeIndex::VEOF) {
            Self::End
        } else if is(SpecialCodeIndex::VKILL) {
            Self::EraseLine
        } else if is(SpecialCodeIndex::VWERASE) {
            Self::EraseWord
        } else if is(SpecialCodeIndex::VSUSP) {
            Self::Suspend
        // Which of the two a keyboard sends is often not what the terminal is set to.
        } else if is(SpecialCodeIndex::VERASE) || matches!(byte, BACKSPACE | DELETE) {
            Self::Erase
        } else {
            Self::Text
        }
    }
}

/// Removes the last character, which has several bytes when it is not ASCII.
fn erase_character(line: &mut Vec<u8>) {
    while let Some(byte) = line.pop() {
        let continues_a_character = byte & 0b1100_0000 == 0b1000_0000;
        if !continues_a_character {
            break;
        }
    }
}

/// Removes everything after the last space, and first the spaces at the end.
fn erase_word(line: &mut Vec<u8>) {
    let end = line.trim_ascii_end().len();
    let start = line[..end].iter().rposition(u8::is_ascii_whitespace);
    line.truncate(start.map_or(0, |space| space + 1));
}
