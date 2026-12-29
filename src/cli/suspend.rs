use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use wtctl_model::ResourceName;

use super::detach_lock::refuse_during_detach;
use super::error::{Error, NotSuspended};
use super::shown_suspension::{RESUMING, ShownSuspension};
use super::state::State;
use super::{args, folder, git, hooks, resources};
use crate::orchestrator::{StoppedResource, Suspended};
use crate::protocol::Asker;

#[derive(Serialize)]
pub(super) struct Suspend {
    /// In the order in which git lists their worktrees.
    environments: Vec<Environment>,
}

#[derive(Serialize)]
struct Environment {
    worktree: String,
    #[serde(rename = "environment")]
    id: String,
    /// There is none when nothing in the environment can stop.
    suspended: Option<ShownSuspension>,
    /// Those that can stop, sorted by name.
    resources: Vec<Resource>,
}

#[derive(Serialize)]
struct Resource {
    #[serde(flatten)]
    name: ResourceName,
    kind: String,
}

/// Stops what runs in the environment of the current worktree, or of the others that the command
/// line asks for. It does not count as a use of any of them.
pub(super) async fn suspend(args: args::Suspend) -> Result<Suspend, Error> {
    hooks::refuse_inside()?;
    let current = git::root().await?;
    let args::Suspend { branch, others } = args;
    let environments = if others {
        suspend_others(&current).await?
    } else {
        let root = match branch {
            Some(branch) => with_branch(branch).await?,
            None => current,
        };
        refuse_during_detach(&root)?;
        let (environment, _) = state(&root).await?.attached(&root)?;
        vec![Environment::suspend(&root, environment).await?]
    };
    Ok(Suspend { environments })
}

/// The root of the worktree that has the branch checked out.
async fn with_branch(branch: String) -> Result<PathBuf, Error> {
    let mut worktrees = git::worktrees().await?.into_iter();
    let found = worktrees.find(|(_, checked_out)| checked_out.as_deref() == Some(&branch));
    match found {
        Some((root, _)) => Ok(root),
        None => Err(Error::BranchNotCheckedOut(branch)),
    }
}

/// Suspends the environment of every worktree but the current one, also when it fails for some.
async fn suspend_others(current: &Path) -> Result<Vec<Environment>, Error> {
    let mut environments = Vec::new();
    let mut failures = Vec::new();
    for (worktree, _) in git::worktrees().await? {
        if folder::is_same(&worktree, current) {
            continue;
        }
        match suspend_if_attached(&worktree).await {
            Ok(environment) => environments.extend(environment),
            Err(error) => failures.push(NotSuspended { worktree, error }),
        }
    }
    if failures.is_empty() {
        return Ok(environments);
    }
    environments.retain(|environment| environment.suspended.is_some());
    let suspended = environments.into_iter().map(|it| it.worktree).collect();
    Err(Error::SuspendIncomplete {
        failures,
        suspended,
    })
}

async fn suspend_if_attached(root: &Path) -> Result<Option<Environment>, Error> {
    match state(root).await? {
        State::Attached { environment, .. } => {
            refuse_during_detach(root)?;
            Environment::suspend(root, environment.id).await.map(Some)
        }
        State::NotAttached | State::Copied | State::Unknown { .. } => Ok(None),
    }
}

async fn state(root: &Path) -> Result<State, Error> {
    State::of_claim(folder::read(root)?, &[], Asker::Onlooker).await
}

impl Environment {
    /// `root` is that of the worktree that has it.
    async fn suspend(root: &Path, id: String) -> Result<Self, Error> {
        let Suspended {
            suspension,
            resources,
        } = resources::suspend(&id).await?;
        let resources = resources.into_iter();
        let resources = resources.map(|StoppedResource { name, kind }| Resource { name, kind });
        Ok(Self {
            worktree: root.display().to_string(),
            id,
            suspended: suspension.map(ShownSuspension::from),
            resources: resources.collect(),
        })
    }
}

impl fmt::Display for Environment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            worktree,
            id,
            suspended: _,
            resources,
        } = self;
        if resources.is_empty() {
            return write!(f, "environment {id} of {worktree} has nothing to stop");
        }
        let names: Vec<_> = resources.iter().map(|it| it.name.to_string()).collect();
        let names = names.join(", ");
        write!(f, "suspended environment {id} of {worktree}: {names}")
    }
}

impl fmt::Display for Suspend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.environments.is_empty() {
            return f.write_str("no other worktree has an environment");
        }
        for (index, environment) in self.environments.iter().enumerate() {
            let line_break = if index == 0 { "" } else { "\n" };
            write!(f, "{line_break}{environment}")?;
        }
        let mut environments = self.environments.iter();
        if environments.any(|environment| !environment.resources.is_empty()) {
            write!(
                f,
                "\nthe data and the ports stay; in the worktree, {RESUMING} start it again"
            )?;
        }
        Ok(())
    }
}
