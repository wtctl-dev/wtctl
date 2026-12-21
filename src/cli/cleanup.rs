use std::collections::HashSet;
use std::fmt;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use wtctl_model::EnvironmentRecord;

use super::client::{self, Removal};
use super::error::Error;
use super::folder::{self, Claim};
use super::git;

pub(super) struct Cleanup {
    /// In the order they were given.
    removed: Vec<Removed>,
}

struct Removed {
    id: String,
    last_known_path: Option<String>,
}

impl From<EnvironmentRecord> for Removed {
    fn from(record: EnvironmentRecord) -> Self {
        Self {
            id: record.id,
            last_known_path: record.last_known_path,
        }
    }
}

/// Removes the environments, as `detach` would. It changes no file in any
/// worktree, because the path of a worktree is not known for certain.
pub(super) async fn cleanup(mut environments: Vec<String>) -> Result<Cleanup, Error> {
    // An ID given twice would be removed once and then not be found.
    let mut seen = HashSet::new();
    environments.retain(|id| seen.insert(id.clone()));
    refuse_attached(&environments).await?;

    let mut removed = Vec::new();
    let mut not_found = Vec::new();
    for environment in environments {
        let removal = match client::remove_environment(environment.clone()).await {
            Ok(removal) => removal,
            Err(error) if removed.is_empty() => return Err(error),
            // Run again, the command would not find these.
            Err(error) => {
                return Err(Error::CutShort {
                    removed: ids(removed),
                    source: Box::new(error),
                });
            }
        };
        match removal {
            Removal::Removed(record) => removed.push(record.into()),
            // Nothing more is known of it than the ID.
            Removal::NotFoundOnRepeat => removed.push(Removed {
                id: environment,
                last_known_path: None,
            }),
            Removal::NotFound => not_found.push(environment),
        }
    }
    if not_found.is_empty() {
        Ok(Cleanup { removed })
    } else {
        Err(Error::EnvironmentNotFound {
            not_found,
            removed: ids(removed),
        })
    }
}

fn ids(removed: Vec<Removed>) -> Vec<String> {
    removed.into_iter().map(|removed| removed.id).collect()
}

/// Fails when a worktree of the repository the command runs in has one of the
/// environments. Outside a worktree, there is nothing to compare with.
async fn refuse_attached(environments: &[String]) -> Result<(), Error> {
    let Some(root) = git::root_if_any().await? else {
        return Ok(());
    };
    // Git does not list a copy, which the current folder can be.
    let listed = git::worktrees().await?.into_iter().map(|(path, _)| path);
    for worktree in std::iter::once(root).chain(listed) {
        // The person named the ID, so a worktree that cannot be read does not
        // stop them.
        if let Ok(Claim::Environment { id, .. }) = folder::read(&worktree)
            && environments.contains(&id)
        {
            return Err(Error::EnvironmentAttached {
                environment: id,
                worktree,
            });
        }
    }
    Ok(())
}

/// Only people are shown the last known paths.
impl Serialize for Cleanup {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let ids: Vec<_> = self.removed.iter().map(|record| &record.id).collect();
        let mut fields = serializer.serialize_struct("Cleanup", 1)?;
        fields.serialize_field("removed", &ids)?;
        fields.end()
    }
}

impl fmt::Display for Cleanup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines: Vec<_> = self
            .removed
            .iter()
            .map(
                |Removed {
                     id,
                     last_known_path,
                 }| match last_known_path {
                    Some(path) => format!("removed environment {id}, last known path {path}"),
                    None => format!("removed environment {id}"),
                },
            )
            .collect();
        f.write_str(&lines.join("\n"))
    }
}
