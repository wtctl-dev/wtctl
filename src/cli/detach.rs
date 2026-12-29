use std::fmt;
use std::path::Path;

use serde::Serialize;

use super::args::{self, Confirmation};
use super::confirm::{self, Loss, Place};
use super::detach_lock::{DetachLock, refuse_during_detach};
use super::error::Error;
use super::folder::{self, Claim};
use super::hooks::{self, DestroyHooks, FoundDestroyHooks, ListedStep};
use super::output::Warning;
use super::pool::{Pooled, Unfinished};
use super::state::State;
use super::{git, resources};

#[derive(Serialize)]
pub(super) struct Detach {
    worktree: String,
    /// The one that was removed.
    environment: Option<String>,
    /// One for each thing that was left behind, one for each step that failed when the environment
    /// was gone, and one for unfinished work in a worktree of the pool.
    warnings: Vec<Warning>,
    /// How the worktree stands now, if it belongs to the pool.
    pool: Option<Pool>,
    /// The steps that have run, in this order.
    hooks: Vec<ListedStep>,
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

pub(super) async fn detach(confirmation: Confirmation, flag: args::Hooks) -> Result<Detach, Error> {
    hooks::refuse_inside()?;
    let root = git::root().await?;
    refuse_during_detach(&root)?;
    let state = State::of(&root).await?;
    if matches!(state, State::Copied) {
        return Err(Error::WorktreeCopied { worktree: root });
    }
    let environment = state.environment();
    let pooled = Pooled::find(&root)?;
    let unfinished = unfinished(pooled.as_ref()).await?;
    let hooks = match environment {
        Some(_) => FoundDestroyHooks::find(&root, state.config(), flag).await?,
        None => None,
    };
    if let Some(environment) = environment
        && !confirmation.yes
    {
        let place = Place::Worktree {
            path: root.clone(),
            unfinished,
        };
        confirm::confirm(&[Loss::of(environment.to_owned(), place).await?])?;
    }
    // Not earlier, because a failure until here must leave no file behind, and an open question
    // must not keep other commands out.
    let lock = DetachLock::take(&root)?;
    if let Some(environment) = environment {
        refuse_another(&root, environment)?;
    }

    let mut warnings = Vec::new();
    let removed = async {
        let ran = match environment {
            Some(environment) => {
                remove(&root, environment, hooks.as_ref(), &lock, &mut warnings).await?
            }
            None => Vec::new(),
        };
        if let Some(environment) = environment
            && matches!(folder::read(&root)?, Claim::Environment { id, .. } if id != environment)
        {
            warnings.push(Warning {
                name: "worktree".to_owned(),
                message: "the worktree has another environment by now, which stays".to_owned(),
            });
            // The step that made room for it has deleted all that wtctl keeps there, and so the
            // worktree no longer belongs to the pool.
            return Ok((ran, None));
        }
        let pool = match &pooled {
            Some(pooled) => Some(give_back(pooled, &mut warnings).await?),
            None => None,
        };
        // The file that names the environment goes last. If this is cut short, it is still there
        // to say that there is something left to do.
        folder::remove(&root)?;
        Ok::<_, Error>((ran, pool))
    };
    let (ran, pool) = match removed.await {
        Ok(removed) => removed,
        Err(error) => return Err(error.after(warnings)),
    };
    drop(lock);
    Ok(Detach {
        worktree: root.display().to_string(),
        environment: environment.map(str::to_owned),
        warnings,
        pool,
        hooks: ran,
    })
}

/// Removes the environment, and runs the hooks around that. It returns the steps that have run.
async fn remove(
    root: &Path,
    environment: &str,
    hooks: Option<&FoundDestroyHooks>,
    lock: &DetachLock,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<ListedStep>, Error> {
    let Some(found) = hooks else {
        resources::take_down(environment, warnings).await?;
        return Ok(Vec::new());
    };
    let mut hooks = DestroyHooks::of(found, root, environment).await?;
    hooks.before_destroy().await?;
    // A step can delete the lock with all that git ignores, and another command can come then.
    refuse_another(root, environment)?;
    // Without the environment, nothing but the lock keeps other commands from a step that goes on
    // when this process is killed.
    lock.share_with_programs()?;
    resources::take_down(environment, warnings).await?;
    Ok(hooks.after_destroy(warnings).await)
}

/// Gives the worktree back to the pool, unless there is unfinished work. A step can have made some
/// or cleaned it up, and a person can have committed it while the question was open.
async fn give_back(pooled: &Pooled, warnings: &mut Vec<Warning>) -> Result<Pool, Error> {
    let unfinished = pooled.unfinished().await?;
    warnings.extend(let_go(pooled, unfinished.as_ref()).await);
    Ok(match unfinished {
        None => Pool::Free,
        Some(_) => Pool::Unfinished,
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
/// question was open or a step ran. Nobody has agreed to lose that one.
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
