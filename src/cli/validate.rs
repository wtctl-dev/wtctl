use std::fmt;

use serde::Serialize;

use super::error::Error;
use super::hooks::{self, ListedStep};
use super::{config, folder, git};

#[derive(Serialize)]
pub(super) struct Valid {
    config: String,
    namespaces: Vec<Namespace>,
    /// The root config that the commands follow in this worktree, if that can
    /// be told.
    in_force: Option<String>,
    /// Why the commands cannot use it. It does not concern the config that was
    /// checked, which may be the correction.
    in_force_error: Option<Error>,
    /// They are in the order in which they run.
    hooks: Vec<ListedStep>,
    #[serde(skip)]
    differs: bool,
}

#[derive(Serialize)]
struct Namespace {
    name: String,
    path: String,
}

pub(super) async fn validate() -> Result<Valid, Error> {
    let root = git::root().await?;
    let claim = folder::read(&root)?;
    let chosen = claim.config();
    let config = wtctl_config::validate(&root, chosen, git::is_repository, &config::kinds())
        .map_err(|error| config::not_on_disk(error, chosen))?;

    let hooks = hooks::validate(&root, &config).await?;

    let on_branch = match chosen {
        Some(_) => Ok(None),
        None => config::on_base_branch(&root).await,
    };
    let (in_force, read) = match on_branch {
        Ok(Some(parts)) => (
            Some(parts.file().to_owned()),
            parts
                .finish(&config::kinds())
                .map(|other| config.says_the_same(&other))
                .map_err(|error| config::not_on_disk(error, None)),
        ),
        Ok(None) => (Some(config.file.clone()), Ok(true)),
        Err(error) => (None, Err(error)),
    };
    Ok(Valid {
        in_force,
        differs: matches!(read, Ok(false)),
        in_force_error: read.err(),
        hooks,
        config: config.file,
        namespaces: config
            .namespaces
            .into_iter()
            .map(|(name, namespace)| Namespace {
                name,
                path: namespace.path,
            })
            .collect(),
    })
}

impl fmt::Display for Valid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is valid", self.config)?;
        for Namespace { name, path } in &self.namespaces {
            write!(f, "\nnamespace {name} has the folder {path}")?;
        }
        for step in &self.hooks {
            write!(f, "\n{step}")?;
        }
        let in_force = self.in_force.as_deref();
        let name = in_force.unwrap_or("the config on the base branch");
        if let Some(error) = &self.in_force_error {
            write!(
                f,
                "\n{name} is in force, but cannot be used: {}",
                error.in_full()
            )?;
            if in_force.is_some() {
                f.write_str(
                    "\ncommit a correction on the base branch, or use this file in this worktree \
                     with `wtctl attach --config <file>`",
                )?;
            }
            Ok(())
        } else if self.differs {
            write!(
                f,
                "\n{name} is in force, and differs from this file\n\
                 commit the changes on the base branch to put them in force, or try them in this \
                 worktree with `wtctl attach --config <file>`"
            )
        } else if name == self.config {
            f.write_str("\nit is the config in force for this worktree")
        } else {
            write!(f, "\n{name} is in force, and says the same")
        }
    }
}
