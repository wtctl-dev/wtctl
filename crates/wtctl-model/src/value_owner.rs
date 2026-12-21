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
    pub fn into_variable(self) -> Option<VariableName> {
        match self {
            Self::Variable(name) => Some(name),
            Self::Resource { .. } => None,
        }
    }
}
