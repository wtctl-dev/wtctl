use std::path::{Path, PathBuf};

use super::client;
use super::error::Error;
use super::folder::{self, Claim};
use crate::protocol::Asker;

/// How a worktree stands with the environment its folder names.
pub(super) enum State {
    Attached {
        environment: String,
        /// The config that was chosen for the worktree.
        config: Option<PathBuf>,
    },
    NotAttached,
    /// The worktree is a copy, and the environment belongs to the original.
    Copied,
    /// The server does not know the environment. What was chosen still counts.
    Unknown {
        config: Option<PathBuf>,
    },
}

impl State {
    /// The state of the worktree a command runs in. It needs a server only if
    /// the worktree names an environment, and then counts as a use of that.
    pub(super) async fn of(root: &Path) -> Result<Self, Error> {
        Self::of_claim(folder::read(root)?, &[], Asker::OwnWorktree).await
    }

    /// `known` are environments the server is known to have. It is asked about
    /// any other one.
    pub(super) async fn of_claim(
        claim: Claim,
        known: &[String],
        asker: Asker,
    ) -> Result<Self, Error> {
        let is_found = match &claim {
            Claim::Environment { id, .. } if !known.contains(id) => {
                client::find_environment(id.clone(), asker).await?
            }
            _ => false,
        };
        Ok(match claim {
            Claim::NoEnvironment => Self::NotAttached,
            Claim::Copied => Self::Copied,
            Claim::Environment { id, config } if is_found || known.contains(&id) => {
                Self::Attached {
                    environment: id,
                    config,
                }
            }
            Claim::Environment { config, .. } => Self::Unknown { config },
        })
    }

    pub(super) fn environment(&self) -> Option<&str> {
        match self {
            Self::Attached { environment, .. } => Some(environment),
            Self::NotAttached | Self::Copied | Self::Unknown { .. } => None,
        }
    }

    pub(super) fn config(&self) -> Option<&Path> {
        match self {
            Self::Attached { config, .. } | Self::Unknown { config } => config.as_deref(),
            Self::NotAttached | Self::Copied => None,
        }
    }
}
