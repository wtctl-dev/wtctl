use std::fmt;
use std::path::Path;

use serde::Serialize;

use super::args::Confirmation;
use super::confirm::{self, Loss, Place};
use super::error::Error;
use super::folder::{self, Claim};
use super::output::Warning;
use super::state::State;
use super::{git, resources};

#[derive(Serialize)]
pub(super) struct Detach {
    worktree: String,
    /// The one that was removed.
    environment: Option<String>,
    /// One for each thing that was left behind.
    warnings: Vec<Warning>,
}

impl Detach {
    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub(super) async fn detach(confirmation: Confirmation) -> Result<Detach, Error> {
    let root = git::root().await?;
    let environment = match State::of(&root).await? {
        State::Attached { environment, .. } => Some(environment),
        State::Copied => return Err(Error::WorktreeCopied { worktree: root }),
        State::NotAttached | State::Unknown { .. } => None,
    };
    if let Some(environment) = &environment
        && !confirmation.yes
    {
        let place = Place::Worktree(root.clone());
        confirm::confirm(&[Loss::of(environment.clone(), place).await?])?;
        refuse_another(&root, environment)?;
    }

    // The folder goes last. If this is cut short, it is still there to say that
    // there is something left to do.
    let mut warnings = Vec::new();
    let removed = async {
        if let Some(environment) = &environment {
            resources::take_down(environment, &mut warnings).await?;
        }
        folder::remove(&root)
    };
    if let Err(error) = removed.await {
        return Err(error.after(warnings));
    }
    Ok(Detach {
        worktree: root.display().to_string(),
        environment,
        warnings,
    })
}

/// Fails when the worktree was given another environment than `confirmed` while the
/// question was open. Nobody has agreed to lose that one.
fn refuse_another(root: &Path, confirmed: &str) -> Result<(), Error> {
    match folder::read(root)? {
        Claim::Environment { id, .. } if id != confirmed => Err(Error::NotConfirmed(
            "nothing was removed, because the worktree has another environment by now",
        )),
        Claim::Copied => Err(Error::WorktreeCopied {
            worktree: root.to_owned(),
        }),
        Claim::Environment { .. } | Claim::NoEnvironment => Ok(()),
    }
}

impl fmt::Display for Detach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let worktree = &self.worktree;
        match &self.environment {
            Some(environment) => write!(
                f,
                "detached {worktree} and removed its environment {environment}"
            ),
            None => write!(f, "{worktree} was not attached"),
        }
    }
}
