use std::fmt;
use std::path::Path;

use serde::Serialize;
use wtctl_config::Config;

use super::error::Error;
use super::folder::Draft;
use super::output::Warning;
use super::state::State;
use super::{client, config, git, resources, vault};
use crate::orchestrator::{self, NoVaultValue, Reason, Removed};

#[derive(Serialize)]
pub(super) struct Attach {
    worktree: String,
    environment: String,
    created: bool,
    /// The file that was chosen in place of the config of the project.
    config: Option<String>,
    /// One for each value of the vault that the config refers to and does not get, and
    /// for each thing that was left behind. They are sorted by name.
    warnings: Vec<Warning>,
    /// There was such a file, and now there is none.
    #[serde(skip)]
    has_gone_back: bool,
    /// The resources that are gone or were created from scratch.
    #[serde(skip)]
    removed: Vec<Removed>,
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

    let worktree = Worktree {
        root: &root,
        config,
        in_force: &in_force,
    };
    let (environment, created) = match state.environment() {
        Some(environment) => {
            worktree.renew(environment, config != before).await?;
            (environment.to_owned(), false)
        }
        None => (worktree.create().await?, true),
    };
    // From here on, the worktree has its environment, so the next run can go on when
    // this fails. No config can hold a resource yet.
    let report = resources::set_up(&in_force.project, &environment, Vec::new()).await?;

    let mut warnings: Vec<_> = missing.iter().map(Warning::from).collect();
    warnings.extend(report.leftovers.iter().map(Warning::from));
    warnings.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Attach {
        worktree: root.display().to_string(),
        environment,
        created,
        config: config.map(|file| file.display().to_string()),
        warnings,
        has_gone_back: before.is_some() && config.is_none(),
        removed: report.removed,
    })
}

/// A worktree that is about to be attached.
struct Worktree<'a> {
    root: &'a Path,
    /// The config that is chosen for it.
    config: Option<&'a Path>,
    in_force: &'a Config,
}

impl Worktree<'_> {
    /// Brings the values of the environment that the worktree has in line with the
    /// config.
    async fn renew(&self, environment: &str, goes_over: bool) -> Result<(), Error> {
        // Making values can replace some. So it comes after the draft, which shows
        // whether the worktree can be written to, and before the worktree goes
        // over to the other config.
        let draft = if goes_over {
            Some(Draft::create(self.root)?)
        } else {
            None
        };
        if let Err(error) = self.make_values(environment).await {
            if let Some(draft) = draft {
                draft.discard();
            }
            return Err(error);
        }
        match draft {
            Some(draft) => draft.finish(environment, self.config),
            None => Ok(()),
        }
    }

    /// Gives the worktree a new environment, and returns its ID.
    async fn create(&self) -> Result<String, Error> {
        // This comes before the request, so that a worktree that cannot be written
        // to does not leave an environment on the server.
        let draft = Draft::create(self.root)?;
        let attempt = draft.attempt().to_owned();
        let project = self.in_force.project.to_string();
        let created = client::create_environment(project, attempt, self.path());
        let environment = match created.await {
            Ok(environment) => environment,
            Err(error) => {
                draft.discard();
                return Err(error);
            }
        };
        let finished = match self.make_values(&environment).await {
            Ok(()) => draft.finish(&environment, self.config),
            Err(error) => {
                draft.discard();
                Err(error)
            }
        };
        if let Err(error) = finished {
            // No worktree has it. If this fails too, `status --all` shows it.
            let _ = client::remove_environment(environment, Vec::new()).await;
            return Err(error);
        }
        Ok(environment)
    }

    async fn make_values(&self, environment: &str) -> Result<(), Error> {
        let wanted = orchestrator::wanted_values(self.in_force);
        let path = Some(self.path());
        match client::make_values(environment.to_owned(), wanted, path).await? {
            Some(_) => Ok(()),
            // Another command can have detached the worktree since.
            None => Err(Error::NotAttached {
                worktree: self.root.to_owned(),
            }),
        }
    }

    /// The server only shows it, so a path that is not text can lose a little.
    fn path(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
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
            removed,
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
        for Removed { resource, reason } in removed {
            let because = resources::because(*reason);
            match reason {
                Reason::SettingsChanged => write!(
                    f,
                    "\ncreated the resource {resource} from scratch, without the data it had, \
                     because {because}"
                )?,
                Reason::NotInConfig => {
                    write!(f, "\nremoved the resource {resource}, because {because}")?;
                }
            }
        }
        Ok(())
    }
}
