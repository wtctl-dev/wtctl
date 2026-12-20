use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

use tokio::signal::unix::{SignalKind, signal};

/// Puts the program that `command` names in the place of this process, which
/// keeps its ID and its open standard streams. Returns only when that fails.
/// Call it in the async runtime.
#[must_use]
pub fn replace(command: &mut Command) -> io::Error {
    let error = command.exec();
    // The attempt has undone that this process ignores the signal of a closed
    // pipe, which would now end it while it reports the error. A handler
    // prevents that too, and takes no `unsafe`.
    let _ = signal(SignalKind::pipe());
    error
}
