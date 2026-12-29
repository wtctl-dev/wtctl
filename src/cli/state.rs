use std::path::{Path, PathBuf};

use wtctl_model::EnvironmentRecord;

use super::client;
use super::error::Error;
use super::folder::{self, Claim};
use crate::protocol::Asker;

/// How a worktree stands with the environment its folder names.
pub(super) enum State {
    Attached {
        environment: EnvironmentRecord,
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

    /// `known` are environments that the server has told of already. It is asked about any other
    /// one.
    pub(super) async fn of_claim(
        claim: Claim,
        known: &[EnvironmentRecord],
        asker: Asker,
    ) -> Result<Self, Error> {
        let (id, config) = match claim {
            Claim::NoEnvironment => return Ok(Self::NotAttached),
            Claim::Copied => return Ok(Self::Copied),
            Claim::Environment { id, config } => (id, config),
        };
        let found = match known.iter().find(|record| record.id == id) {
            Some(record) => Some(record.clone()),
            None => client::find_environment(id, asker).await?,
        };
        Ok(match found {
            Some(environment) => Self::Attached {
                environment,
                config,
            },
            None => Self::Unknown { config },
        })
    }

    /// The environment and the config that was chosen, for a command that needs an
    /// attached worktree. `root` is that of the worktree.
    pub(super) fn attached(self, root: &Path) -> Result<(String, Option<PathBuf>), Error> {
        let worktree = root.to_owned();
        match self {
            Self::Attached {
                environment,
                config,
            } => Ok((environment.id, config)),
            Self::Copied => Err(Error::WorktreeCopied { worktree }),
            Self::NotAttached | Self::Unknown { .. } => Err(Error::NotAttached { worktree }),
        }
    }

    /// The ID of the environment.
    pub(super) fn environment(&self) -> Option<&str> {
        self.record().map(|record| record.id.as_str())
    }

    /// What the server keeps of the environment.
    pub(super) const fn record(&self) -> Option<&EnvironmentRecord> {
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
