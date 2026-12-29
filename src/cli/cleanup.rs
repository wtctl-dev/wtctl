use std::collections::HashSet;
use std::fmt;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use wtctl_model::EnvironmentRecord;

use super::args::Confirmation;
use super::client::{self, Removal};
use super::confirm::{self, Loss, Place};
use super::error::Error;
use super::folder::{self, Claim};
use super::output::Warning;
use super::{git, resources};
use crate::protocol::Asker;

pub(super) struct Cleanup {
    /// In the order they were given.
    removed: Vec<Removed>,
    /// One for each thing that was left behind.
    warnings: Vec<Warning>,
}

impl Cleanup {
    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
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
pub(super) async fn cleanup(
    mut environments: Vec<String>,
    confirmation: Confirmation,
) -> Result<Cleanup, Error> {
    // An ID given twice would be removed once and then not be found.
    let mut seen = HashSet::new();
    environments.retain(|id| seen.insert(id.clone()));
    refuse_attached(&environments).await?;
    if !confirmation.yes {
        confirm(&environments).await?;
        // A worktree can have come back while the question was open.
        refuse_attached(&environments).await?;
    }

    let mut removed = Vec::new();
    let mut not_found = Vec::new();
    let mut warnings = Vec::new();
    for environment in environments {
        let removal = match remove(&environment, &mut warnings).await {
            Ok(removal) => removal,
            Err(error) if removed.is_empty() => return Err(error.after(warnings)),
            // Run again, the command would not find these.
            Err(error) => {
                let error = Error::CutShort {
                    removed: ids(removed),
                    source: Box::new(error),
                };
                return Err(error.after(warnings));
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
        Ok(Cleanup { removed, warnings })
    } else {
        let error = Error::EnvironmentNotFound {
            not_found,
            removed: ids(removed),
        };
        Err(error.after(warnings))
    }
}

async fn remove(environment: &str, warnings: &mut Vec<Warning>) -> Result<Removal, Error> {
    // The text can be anything, and only an environment has a lock.
    let found = client::find_environment(environment.to_owned(), Asker::Onlooker).await?;
    match found {
        Some(record) => resources::take_down(&record.id, warnings).await,
        None => Ok(Removal::NotFound),
    }
}

/// Asks once for all of the environments. Those that the server does not know are left
/// out, because there is nothing to remove.
async fn confirm(environments: &[String]) -> Result<(), Error> {
    let known = client::list_environments(None).await?;
    let mut losses = Vec::new();
    for id in environments {
        if let Some(record) = known.iter().find(|record| record.id == *id) {
            let place = Place::LastKnown(record.last_known_path.clone());
            losses.push(Loss::of(id.clone(), place).await?);
        }
    }
    if losses.is_empty() {
        Ok(())
    } else {
        confirm::confirm(&losses)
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
        let mut fields = serializer.serialize_struct("Cleanup", 2)?;
        fields.serialize_field("removed", &ids)?;
        fields.serialize_field("warnings", &self.warnings)?;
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
