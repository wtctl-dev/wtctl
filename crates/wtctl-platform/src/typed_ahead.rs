use std::io;

use rustix::termios::{QueueSelector, tcflush};

/// Throws away what was typed on the terminal that is standard input and that no program
/// has read yet. It is no answer to a question that comes only now.
pub fn discard_typed_ahead() -> io::Result<()> {
    Ok(tcflush(io::stdin(), QueueSelector::IFlush)?)
}
