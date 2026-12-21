use std::fmt;

use serde::{Deserialize, Serialize};

/// What tells a variable from all others of a project.
///
/// Callers of wtctl see it in this form in the JSON output.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VariableName {
    pub namespace: String,
    /// Its name in that namespace.
    pub name: String,
}

impl fmt::Display for VariableName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.namespace, self.name)
    }
}

/// Whether the characters of `name` are those of an environment variable that every
/// shell can use.
#[must_use]
pub fn is_variable_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
