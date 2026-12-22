use std::fmt;

use crate::{ResourceName, VariableName};

/// Whom a generated value of an environment belongs to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueOwner {
    Variable(VariableName),
    /// A resource can have several. `value` is the name of this one.
    Resource {
        resource: ResourceName,
        value: String,
    },
}

impl ValueOwner {
    #[must_use]
    pub fn namespace(&self) -> &str {
        match self {
            Self::Variable(name) => &name.namespace,
            Self::Resource { resource, .. } => &resource.namespace,
        }
    }

    #[must_use]
    pub fn into_variable(self) -> Option<VariableName> {
        match self {
            Self::Variable(name) => Some(name),
            Self::Resource { .. } => None,
        }
    }
}

/// How a message names the value.
impl fmt::Display for ValueOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Variable(name) => name.fmt(f),
            Self::Resource { resource, value } => write!(f, "`{value}` of the resource {resource}"),
        }
    }
}
