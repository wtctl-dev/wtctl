//! The commands a person or an agent runs, and their human and JSON output.
//!
//! All printing happens here, in `output`. This module never uses `server`:
//! what the two share lives in `orchestrator` and `protocol`.

mod args;
mod error;
mod output;
mod version;

use std::ffi::OsString;
use std::process::ExitCode;

use args::{Command, Request};

/// Runs the command that `args` names, and returns the status to exit with.
/// `args` starts with the name of the program.
pub(crate) fn run(args: &[OsString]) -> ExitCode {
    match args::parse(args) {
        Ok(Request::Help(text)) => output::help(&text),
        Ok(Request::Run(command, format)) => match command {
            Command::Version => output::success(&version::Version::current(), format),
        },
        Err(error) => output::failure(&error, args::requested_format(args)),
    }
}
