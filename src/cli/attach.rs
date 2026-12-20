use std::fmt;

use serde::Serialize;

use super::client;
use super::error::Error;
use super::folder::Draft;
use super::git;
use super::state::State;
use crate::protocol::Request;

#[derive(Serialize)]
pub(super) struct Attach {
    worktree: String,
    environment: String,
    created: bool,
}

pub(super) async fn attach(even_a_copy: bool) -> Result<Attach, Error> {
    let root = git::root().await?;
    let worktree = root.display().to_string();
    match State::of(&root).await? {
        State::Attached(environment) => {
            return Ok(Attach {
                worktree,
                environment,
                created: false,
            });
        }
        State::Copied if !even_a_copy => return Err(Error::WorktreeCopied { worktree: root }),
        State::Copied | State::NotAttached | State::Unknown => {}
    }
    let project = wtctl_config::read(&root)?.project.to_string();

    // This comes before the request, so that a worktree that cannot be written
    // to does not leave an environment on the server.
    let draft = Draft::create(&root)?;
    let attempt = draft.attempt().to_owned();
    let environment = match client::create_environment(project, attempt).await {
        Ok(environment) => environment,
        Err(error) => {
            draft.discard();
            return Err(error);
        }
    };
    if let Err(error) = draft.finish(&environment) {
        // No worktree has it. If this fails too, `status --all` shows it.
        let _ = client::environments(Request::RemoveEnvironment { environment }).await;
        return Err(error);
    }
    Ok(Attach {
        worktree,
        environment,
        created: true,
    })
}

impl fmt::Display for Attach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            worktree,
            environment,
            created,
        } = self;
        if *created {
            write!(f, "attached {worktree} to new environment {environment}")
        } else {
            write!(
                f,
                "{worktree} is already attached to environment {environment}"
            )
        }
    }
}
