use std::fmt;

use serde::Serialize;

use super::error::Error;
use super::output::Warning;
use super::state::State;
use super::{folder, git, resources};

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

pub(super) async fn detach() -> Result<Detach, Error> {
    let root = git::root().await?;
    let environment = match State::of(&root).await? {
        State::Attached { environment, .. } => Some(environment),
        State::Copied => return Err(Error::WorktreeCopied { worktree: root }),
        State::NotAttached | State::Unknown { .. } => None,
    };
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
