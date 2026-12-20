use std::path::Path;

use super::client;
use super::error::Error;
use super::folder::{self, Claim};
use crate::protocol::Request;

/// How a worktree stands with the environment its folder names.
pub(super) enum State {
    /// It holds the ID of the environment.
    Attached(String),
    NotAttached,
    /// The worktree is a copy, and the environment belongs to the original.
    Copied,
    /// The server does not know the environment.
    Unknown,
}

impl State {
    /// `known` are environments the server knows. The one that is claimed has
    /// to be among them, if it knows that one.
    pub(super) fn new(claim: Claim, known: &[String]) -> Self {
        match claim {
            Claim::NoEnvironment => Self::NotAttached,
            Claim::Copied => Self::Copied,
            Claim::Environment(id) if known.contains(&id) => Self::Attached(id),
            Claim::Environment(_) => Self::Unknown,
        }
    }

    /// It needs a server only if the worktree names an environment.
    pub(super) async fn of(root: &Path) -> Result<Self, Error> {
        let claim = folder::read(root)?;
        let known = if let Claim::Environment(id) = &claim {
            let environment = id.clone();
            client::environments(Request::FindEnvironment { environment }).await?
        } else {
            Vec::new()
        };
        Ok(Self::new(claim, &known))
    }

    pub(super) fn environment(&self) -> Option<&str> {
        match self {
            Self::Attached(id) => Some(id),
            Self::NotAttached | Self::Copied | Self::Unknown => None,
        }
    }
}
