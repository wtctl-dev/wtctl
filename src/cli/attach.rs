use std::fmt;
use std::path::Path;

use serde::Serialize;

use super::error::Error;
use super::folder::Draft;
use super::output::Warning;
use super::state::State;
use super::{client, config, git, vault};
use crate::orchestrator::{self, NoVaultValue};

#[derive(Serialize)]
pub(super) struct Attach {
    worktree: String,
    environment: String,
    created: bool,
    /// The file that was chosen in place of the config of the project.
    config: Option<String>,
    /// One for each value of the vault that the config refers to and does not get.
    warnings: Vec<Warning>,
    /// There was such a file, and now there is none.
    #[serde(skip)]
    has_gone_back: bool,
}

/// `file` is a config to use from now on, and `go_back` ends the use of one.
pub(super) async fn attach(
    even_a_copy: bool,
    file: Option<&Path>,
    go_back: bool,
) -> Result<Attach, Error> {
    let root = git::root().await?;
    let chosen = match file {
        Some(file) => Some(config::choose(&root, file)?),
        None => None,
    };
    let state = State::of(&root).await?;
    if matches!(state, State::Copied) && !even_a_copy {
        return Err(Error::WorktreeCopied { worktree: root });
    }
    let before = state.config();
    let config = match &chosen {
        Some(file) => Some(file.as_path()),
        None if go_back => None,
        None => before,
    };
    let in_force = config::in_force(&root, config).await?.config;
    // This comes before anything is made, so that nothing is left behind when it
    // fails.
    let missing = vault::missing(&in_force, state.environment()).await?;
    let attached = |environment: String, created| Attach {
        worktree: root.display().to_string(),
        environment,
        created,
        config: config.map(|file| file.display().to_string()),
        warnings: missing.iter().map(Warning::from).collect(),
        has_gone_back: before.is_some() && config.is_none(),
    };

    // The server only shows it, so a path that is not text can lose a little.
    let path = root.to_string_lossy().into_owned();
    let make_values = async |environment: &str| {
        let wanted = orchestrator::wanted_values(&in_force);
        let path = Some(path.clone());
        let made = client::make_values(environment.to_owned(), wanted, path).await?;
        // Another command can have detached the worktree since.
        made.ok_or_else(|| Error::NotAttached {
            worktree: root.clone(),
        })
    };

    if let Some(environment) = state.environment() {
        // Making values can replace some. So it comes after the draft, which shows
        // whether the worktree can be written to, and before the worktree goes
        // over to the other config.
        let draft = if config == before {
            None
        } else {
            Some(Draft::create(&root)?)
        };
        if let Err(error) = make_values(environment).await {
            if let Some(draft) = draft {
                draft.discard();
            }
            return Err(error);
        }
        if let Some(draft) = draft {
            draft.finish(environment, config)?;
        }
        return Ok(attached(environment.to_owned(), false));
    }

    // This comes before the request, so that a worktree that cannot be written
    // to does not leave an environment on the server.
    let draft = Draft::create(&root)?;
    let attempt = draft.attempt().to_owned();
    let project = in_force.project.to_string();
    let created = client::create_environment(project, attempt, path.clone());
    let environment = match created.await {
        Ok(environment) => environment,
        Err(error) => {
            draft.discard();
            return Err(error);
        }
    };
    let finished = match make_values(&environment).await {
        Ok(_) => draft.finish(&environment, config),
        Err(error) => {
            draft.discard();
            Err(error)
        }
    };
    if let Err(error) = finished {
        // No worktree has it. If this fails too, `status --all` shows it.
        let _ = client::remove_environment(environment).await;
        return Err(error);
    }
    Ok(attached(environment, true))
}

impl Attach {
    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl From<&NoVaultValue> for Warning {
    fn from(missing: &NoVaultValue) -> Self {
        Self {
            name: missing.name().to_string(),
            message: missing.to_string(),
        }
    }
}

impl fmt::Display for Attach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            worktree,
            environment,
            created,
            config,
            warnings: _,
            has_gone_back,
        } = self;
        if *created {
            write!(f, "attached {worktree} to new environment {environment}")?;
        } else {
            write!(
                f,
                "{worktree} is already attached to environment {environment}"
            )?;
        }
        if let Some(config) = config {
            write!(f, "\nit uses the config {config}")?;
        } else if *has_gone_back {
            f.write_str("\nit uses the config of the project again")?;
        }
        Ok(())
    }
}
