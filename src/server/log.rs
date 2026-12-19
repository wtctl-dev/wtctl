use std::fmt::Display;
use std::io::{self, Write};

/// Writes one line of the server's log on standard error. Whoever starts the
/// server decides where that leads.
pub(super) fn line(text: impl Display) {
    // Nobody reading the log is no reason for the server to stop.
    let _ = io::stderr().write_all(format!("{text}\n").as_bytes());
}
