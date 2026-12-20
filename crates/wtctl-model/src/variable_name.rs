use std::fmt;

use serde::{Deserialize, Serialize};

/// What tells a variable from all others of a project.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VariableName {
    pub namespace: String,
    /// Its name in that namespace.
    #[serde(rename = "variable")]
    pub name: String,
}

impl fmt::Display for VariableName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.namespace, self.name)
    }
}
