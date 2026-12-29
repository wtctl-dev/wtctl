use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reason {
    /// It is then created again.
    Rebuilt(Cause),
    NotInConfig,
}

/// Why a resource that the config has is created from scratch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cause {
    SettingsChanged,
    /// The resource with this name is removed, and what was inside of it is gone with it.
    HostRemoved(ResourceName),
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SettingsChanged => write!(f, "its settings have changed"),
            Self::HostRemoved(host) => {
                write!(
                    f,
                    "the resource {host} that it was in was removed or rebuilt"
                )
            }
        }
    }
}

/// What `attach` did with a resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    /// It was as the config says already.
    Kept,
    Created,
    /// It was begun earlier.
    Finished,
    /// It has new values, and kept its data.
    Renewed,
    /// It was created from scratch.
    Rebuilt(#[serde(skip)] Cause),
    /// The config no longer has it.
    Removed,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) kind: String,
    pub(crate) action: Action,
}

/// What a person should know after the resources were set up, or after that failed. Nothing
/// else knows of it any more.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// What came of each resource that is done.
    pub(crate) outcomes: BTreeMap<ResourceName, Outcome>,
    /// Each that was removed, also one that was to be created again.
    pub(crate) removed: Vec<Removed>,
    pub(crate) leftovers: Vec<Leftover>,
}

impl Report {
    pub(super) fn add(&mut self, resource: ResourceName, kind: String, action: Action) {
        self.outcomes.insert(resource, Outcome { kind, action });
    }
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
    /// It stays ready, although its data can be gone.
    NotStarted {
        resource: ResourceName,
        reason: Failure,
    },
    /// It is there, and may still have its old values.
    NotRenewed {
        resource: ResourceName,
        reason: Failure,
    },
    NotRemoved(Unremovable),
    /// Another command has removed the environment. What was created is removed again.
    EnvironmentGone,
}
