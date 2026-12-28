use std::fmt;
use std::path::Path;

use serde::Serialize;

use super::args::Confirmation;
use super::confirm::{self, Loss, Place};
use super::error::Error;
use super::folder::{self, Claim};
use super::output::Warning;
use super::pool::{Pooled, Unfinished};
use super::state::State;
use super::{git, hooks, resources};

#[derive(Serialize)]
pub(super) struct Detach {
    worktree: String,
    /// The one that was removed.
    environment: Option<String>,
    /// One for each thing that was left behind, and one for unfinished work in a worktree of the
    /// pool.
    warnings: Vec<Warning>,
    /// How the worktree stands now, if it belongs to the pool.
    pool: Option<Pool>,
}

/// A detached worktree is never leased.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Pool {
    Free,
    Unfinished,
}

impl Detach {
    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub(super) async fn detach(confirmation: Confirmation) -> Result<Detach, Error> {
    hooks::refuse_inside()?;
    let root = git::root().await?;
    let environment = match State::of(&root).await? {
        State::Attached { environment, .. } => Some(environment),
        State::Copied => return Err(Error::WorktreeCopied { worktree: root }),
        State::NotAttached | State::Unknown { .. } => None,
    };
    let pooled = Pooled::find(&root)?;
    let mut unfinished = unfinished(pooled.as_ref()).await?;
    if let Some(environment) = &environment
        && !confirmation.yes
    {
        let place = Place::Worktree {
            path: root.clone(),
            unfinished,
        };
        confirm::confirm(&[Loss::of(environment.clone(), place).await?])?;
        refuse_another(&root, environment)?;
        // The work can have been committed while the question was open.
        unfinished = self::unfinished(pooled.as_ref()).await?;
    }

    let mut warnings = Vec::new();
    let removed = async {
        if let Some(environment) = &environment {
            resources::take_down(environment, &mut warnings).await?;
        }
        if let Some(pooled) = &pooled {
            warnings.extend(let_go(pooled, unfinished.as_ref()).await);
        }
        // The file that names the environment goes last. If this is cut short, it is still there
        // to say that there is something left to do.
        folder::remove(&root)
    };
    if let Err(error) = removed.await {
        return Err(error.after(warnings));
    }
    Ok(Detach {
        worktree: root.display().to_string(),
        environment,
        warnings,
        pool: pooled.map(|_| match unfinished {
            None => Pool::Free,
            Some(_) => Pool::Unfinished,
        }),
    })
}

async fn unfinished(pooled: Option<&Pooled>) -> Result<Option<Unfinished>, Error> {
    match pooled {
        Some(pooled) => pooled.unfinished().await,
        None => Ok(None),
    }
}

/// Lets go of the branch, so that it can be checked out elsewhere. With unfinished work, the
/// worktree stays as it is. There is a warning when it keeps its branch.
async fn let_go(pooled: &Pooled, unfinished: Option<&Unfinished>) -> Option<Warning> {
    let message = match unfinished {
        Some(unfinished) => unfinished.advice(&pooled.root),
        None => match pooled.let_go().await {
            Ok(()) => return None,
            Err(error) => format!("the worktree may still have its branch: {error}"),
        },
    };
    Some(Warning {
        name: "worktree".to_owned(),
        message,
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
        }?;
        match self.pool {
            Some(Pool::Free) => f.write_str("\nit is free for the next `wtctl lease`"),
            // There is a warning about it.
            Some(Pool::Unfinished) | None => Ok(()),
        }
    }
}
