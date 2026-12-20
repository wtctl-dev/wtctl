use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

use super::error::Error;
use super::state::State;
use super::{client, folder, git};
use crate::protocol::Request;

pub(super) struct Worktree {
    path: PathBuf,
    branch: Option<String>,
    /// Whatever is wrong with one worktree, `all` still reports on the others.
    state: Result<State, Error>,
    /// The command was run in it.
    is_current: bool,
}

pub(super) async fn current() -> Result<Worktree, Error> {
    let path = git::root().await?;
    Ok(Worktree {
        state: Ok(State::of(&path).await?),
        branch: git::branch().await?,
        path,
        is_current: true,
    })
}

#[derive(Serialize)]
pub(super) struct Project {
    worktrees: Vec<Worktree>,
    /// The environments that none of the worktrees has. Others can have them:
    /// a worktree of another clone, or a copy, which git does not list.
    unmatched: Vec<String>,
}

pub(super) async fn all() -> Result<Project, Error> {
    let root = git::root().await?;
    let project = wtctl_config::read(&root)?.project.to_string();
    let known = client::environments(Request::ListEnvironments { project }).await?;

    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let current = real(&root);
    let state = |path: &Path| folder::read(path).map(|claim| State::new(claim, &known));
    let mut worktrees = Vec::new();
    for (path, branch) in git::worktrees().await? {
        // Git lists a deleted worktree until it is pruned, and in a submodule,
        // it lists the folder of the repository as one. A folder that cannot be
        // entered is still a worktree.
        let is_worktree = match path.join(".git").symlink_metadata() {
            Ok(_) => true,
            Err(error) => !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
        };
        if is_worktree {
            worktrees.push(Worktree {
                state: state(&path),
                is_current: real(&path) == current,
                path,
                branch,
            });
        }
    }
    if !worktrees.iter().any(|worktree| worktree.is_current) {
        worktrees.push(Worktree {
            state: state(&root),
            branch: git::branch().await?,
            path: root,
            is_current: true,
        });
    }

    let is_unmatched = |id: &String| {
        worktrees
            .iter()
            .all(|worktree| worktree.environment() != Some(id))
    };
    let unmatched = known.into_iter().filter(is_unmatched).collect();
    Ok(Project {
        worktrees,
        unmatched,
    })
}

impl Worktree {
    fn environment(&self) -> Option<&str> {
        self.state.as_ref().ok()?.environment()
    }
}

impl Serialize for Worktree {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = match self.state {
            Ok(State::Attached(_)) => "attached",
            Ok(State::NotAttached) => "not_attached",
            Ok(State::Copied) => "copied",
            Ok(State::Unknown) => "unknown",
            Err(_) => "unreadable",
        };
        let mut fields = serializer.serialize_struct("Worktree", 5)?;
        fields.serialize_field("worktree", &self.path.display().to_string())?;
        fields.serialize_field("branch", &self.branch)?;
        fields.serialize_field("environment", &self.environment())?;
        fields.serialize_field("state", state)?;
        fields.serialize_field("current", &self.is_current)?;
        fields.end()
    }
}

impl fmt::Display for Worktree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let branch = self.branch.as_deref().unwrap_or("no branch");
        write!(f, "{} ({branch}) ", self.path.display())?;
        match &self.state {
            Ok(State::Attached(id)) => write!(f, "is attached to environment {id}"),
            Ok(State::NotAttached) => {
                f.write_str("is not attached\nrun `wtctl attach` to give it an environment")
            }
            Ok(State::Copied) => f.write_str(
                "counts as a copy: its `.wtctl` folder was copied or recreated\n\
                 run `wtctl attach --override` to give it an environment of its own",
            ),
            Ok(State::Unknown) => f.write_str(
                "is not attached: the server does not know its environment\n\
                 run `wtctl attach` to give it a new one",
            ),
            Err(error) => write!(f, "is unreadable: {error}"),
        }
    }
}

impl fmt::Display for Project {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rows = vec![[" ", "WORKTREE", "BRANCH", "ENVIRONMENT"].map(str::to_owned)];
        for worktree in &self.worktrees {
            let state = match &worktree.state {
                Ok(State::Attached(id)) => id,
                Ok(State::NotAttached) => "not attached",
                Ok(State::Copied) => "copied",
                Ok(State::Unknown) => "unknown",
                Err(_) => "unreadable",
            };
            rows.push([
                if worktree.is_current { "*" } else { " " }.to_owned(),
                worktree.path.display().to_string(),
                worktree.branch.clone().unwrap_or_else(|| "-".to_owned()),
                state.to_owned(),
            ]);
        }
        for id in &self.unmatched {
            rows.push([" ", "no worktree here", "-", id].map(str::to_owned));
        }

        let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max();
        let (paths, branches) = (width(1).unwrap_or(0), width(2).unwrap_or(0));
        let lines: Vec<_> = rows
            .iter()
            .map(|[mark, path, branch, state]| {
                format!("{mark} {path:<paths$}  {branch:<branches$}  {state}")
            })
            .collect();
        f.write_str(&lines.join("\n"))
    }
}
