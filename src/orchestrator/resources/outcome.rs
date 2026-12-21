use std::fmt;

use wtctl_adapters::{Failure, LeftBehind};
use wtctl_model::ResourceName;

/// Something of a resource that is still there, although wtctl keeps no record of it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Leftover {
    Part {
        resource: ResourceName,
        part: LeftBehind,
    },
    /// Any part of it can be there.
    Whole(Unremovable),
}

/// A resource that cannot be removed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unremovable {
    pub(crate) resource: ResourceName,
    /// What it is and where.
    pub(crate) description: String,
    pub(crate) reason: Failure,
}

impl Leftover {
    pub(crate) const fn resource(&self) -> &ResourceName {
        match self {
            Self::Part { resource, .. } | Self::Whole(Unremovable { resource, .. }) => resource,
        }
    }
}

impl fmt::Display for Leftover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Part {
                resource,
                part: LeftBehind { part, because_of },
            } => write!(
                f,
                "a part of the resource {resource} was left behind, {part}, because of {because_of}"
            ),
            Self::Whole(Unremovable {
                resource,
                description,
                reason,
            }) => write!(
                f,
                "the resource {resource} was left behind, {description}, because {reason}"
            ),
        }
    }
}

/// A resource that `attach` has removed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Removed {
    pub(crate) resource: ResourceName,
    pub(crate) reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    /// It is then created again.
    SettingsChanged,
    NotInConfig,
}

/// What a person should know after the resources were set up, or after that failed. Nothing
/// else knows of it any more.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) removed: Vec<Removed>,
    pub(crate) leftovers: Vec<Leftover>,
}

/// Why the resources of an environment are not as the config says.
#[derive(Debug)]
pub(crate) enum NotSetUp<E> {
    /// The server did not do what it was asked.
    Records(E),
    NotCreated {
        resource: ResourceName,
        reason: Failure,
    },
    NotRemoved(Unremovable),
    /// Another command has removed the environment. What was created is removed again.
    EnvironmentGone,
}
