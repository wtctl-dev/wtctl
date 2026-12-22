use std::fmt;

use serde::{Deserialize, Serialize};

/// What tells a variable from all others of a project.
///
/// Callers of wtctl see it in this form in the JSON output.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VariableName {
    pub namespace: String,
    /// Without one, it has the default value.
    pub variant: Option<String>,
    /// Its name in that namespace.
    pub name: String,
}

impl VariableName {
    #[must_use]
    pub fn set(&self) -> SetName<'_> {
        SetName {
            namespace: &self.namespace,
            variant: self.variant.as_deref(),
        }
    }
}

impl fmt::Display for VariableName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.set(), self.name)
    }
}

/// What tells the variables that one program gets from those of others: they are the default
/// ones of a namespace, or those of one of its variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SetName<'a> {
    pub namespace: &'a str,
    pub variant: Option<&'a str>,
}

impl<'a> SetName<'a> {
    #[must_use]
    pub const fn default_of(namespace: &'a str) -> Self {
        Self {
            namespace,
            variant: None,
        }
    }

    /// The variable of this set that is called `name`.
    #[must_use]
    pub fn variable(self, name: &str) -> VariableName {
        VariableName {
            namespace: self.namespace.to_owned(),
            variant: self.variant.map(ToOwned::to_owned),
            name: name.to_owned(),
        }
    }
}

impl fmt::Display for SetName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.variant {
            None => f.write_str(self.namespace),
            Some(variant) => write!(f, "{}.{variant}", self.namespace),
        }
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
