use std::fmt::Display;
use std::io::{self, Write};
use std::process::ExitCode;

use serde::Serialize;

use super::error::{Advice, Error};

/// Raised when a field in any command's JSON is removed or renamed, or
/// changes its type or meaning. Adding a field does not raise it.
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Human,
    Json,
    FormattedJson,
}

impl Format {
    pub(super) fn from_flags(json: bool, formatted: bool) -> Self {
        match (json, formatted) {
            (false, _) => Self::Human,
            (true, false) => Self::Json,
            (true, true) => Self::FormattedJson,
        }
    }
}

/// The one JSON document a command prints.
#[derive(Serialize)]
struct Document<'a, T> {
    schema_version: u32,
    #[serde(flatten)]
    outcome: Outcome<'a, T>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome<'a, T> {
    Data(&'a T),
    Error(&'a Error),
}

/// Prints a command's result. `Display` is its human form, and `Serialize`,
/// which must give an object, is its JSON form.
pub(super) fn success<T: Display + Serialize>(result: &T, format: Format) -> ExitCode {
    let printed = match format {
        Format::Human => {
            let text = result.to_string();
            // A result that has nothing to say is not an empty line.
            print(&if text.is_empty() { text } else { text + "\n" })
        }
        Format::Json | Format::FormattedJson => print_json(Outcome::Data(result), format),
    };
    exit_code(&printed, ExitCode::SUCCESS)
}

/// Ends a command that succeeded and has nothing to report. In JSON, that is an
/// empty object.
pub(super) fn nothing(format: Format) -> ExitCode {
    #[derive(Serialize)]
    struct Nothing {}

    match format {
        Format::Human => ExitCode::SUCCESS,
        Format::Json | Format::FormattedJson => exit_code(
            &print_json(Outcome::Data(&Nothing {}), format),
            ExitCode::SUCCESS,
        ),
    }
}

/// Something that a command could not do, although it succeeded.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Warning {
    /// What it is about, such as a variable.
    pub(super) name: String,
    pub(super) message: String,
}

/// Prints warnings where they do not mix with the result. A command whose JSON
/// document holds them does not print them too.
pub(super) fn warnings(warnings: &[Warning]) {
    let mut lines = String::new();
    for warning in warnings {
        lines.push_str("warning: ");
        lines.push_str(&in_one_line(&warning.message));
        lines.push('\n');
    }
    // A command does not fail because nobody can read its warnings.
    let _ = io::stderr().write_all(lines.as_bytes());
}

/// Tells what a command is about to do, when that can take a while. It does not mix with the
/// result.
pub(super) fn progress(text: &str) {
    let line = in_one_line(text) + "\n";
    let _ = io::stderr().write_all(line.as_bytes());
}

/// The name of a file can hold a line break.
pub(super) fn in_one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            line.extend(c.escape_default());
        } else {
            line.push(c);
        }
    }
    line
}

/// Prints a question where it does not mix with the result. The answer follows on the
/// same line.
pub(super) fn question(text: &str) -> io::Result<()> {
    io::stderr().write_all(text.as_bytes())
}

pub(super) fn failure(error: &Error, format: Format) -> ExitCode {
    let code = error.code();
    let status = ExitCode::from(code.exit_status());

    if format == Format::Human {
        let text = match error {
            Error::Usage {
                advice: Advice::Help(help),
                ..
            } => help.clone(),
            Error::Usage {
                advice: Advice::Hint(hint),
                ..
            } => format!("error[{}]: {error}\n\n{hint}", code.as_str()),
            _ => format!("error[{}]: {}\n", code.as_str(), error.in_full()),
        };
        // There is nowhere left to report that standard error is closed, and
        // the status still tells the caller about the failure itself.
        let _ = io::stderr().write_all(text.as_bytes());
        warnings(error.warnings());
        return status;
    }

    // The document of a failure has no place for them.
    warnings(error.warnings());
    exit_code(&print_json(Outcome::<()>::Error(error), format), status)
}

/// Prints help, which is text whatever the format asked for.
pub(super) fn help(text: &str) -> ExitCode {
    exit_code(&print(text), ExitCode::SUCCESS)
}

fn print_json<T: Serialize>(outcome: Outcome<'_, T>, format: Format) -> io::Result<()> {
    let document = Document {
        schema_version: SCHEMA_VERSION,
        outcome,
    };
    let mut text = if format == Format::FormattedJson {
        serde_json::to_string_pretty(&document)?
    } else {
        serde_json::to_string(&document)?
    };
    text.push('\n');
    print(&text)
}

/// Unlike `println!`, this does not panic when the reader has closed the
/// pipe.
fn print(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}

/// A caller that did not get the output must not be told that all is well.
fn exit_code(printed: &io::Result<()>, status: ExitCode) -> ExitCode {
    if printed.is_ok() {
        status
    } else {
        ExitCode::FAILURE
    }
}
