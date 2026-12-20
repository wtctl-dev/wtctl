use std::fmt::{self, Write};
use std::path::PathBuf;

use serde::Serialize;

/// Something in a config that keeps it from being used. Its fields are part of
/// the JSON output of wtctl.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub file: String,
    pub line: Option<u64>,
    /// The setting after those it is in, with dots between them.
    pub key: Option<String>,
    pub message: String,
    /// The variable that a reference names and its namespace does not have. The
    /// shell may have one of that name, which this crate cannot tell.
    #[serde(skip)]
    pub missing_variable: Option<String>,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = self.line.map(|line| format!(":{line}"));
        let key = self.key.as_ref().map(|key| format!(": {key}"));
        let text = [
            &self.file,
            line.as_deref().unwrap_or_default(),
            key.as_deref().unwrap_or_default(),
            ": ",
            &self.message,
        ]
        .concat();
        // A key or a path can hold a line break, and a problem takes one line.
        for c in text.chars() {
            if c.is_control() {
                write!(f, "{}", c.escape_default())?;
            } else {
                f.write_char(c)?;
            }
        }
        Ok(())
    }
}

/// Why there is no config to work with.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("there is no config in {}", .0.display())]
    NotFound(PathBuf),
    /// There is at least one problem.
    #[error("the config has problems")]
    Invalid(Vec<Problem>),
}
