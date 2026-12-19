use std::io;

/// Sends the server's log to standard error. Whoever starts the server decides
/// where that leads.
pub(super) fn init() {
    // It fails only when the process has a log already.
    let _ = tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_ansi(false)
        .with_target(false)
        // It would report a failed write on standard error, and panic when
        // that is closed. Nobody reading the log is no reason to stop.
        .log_internal_errors(false)
        .try_init();
}
