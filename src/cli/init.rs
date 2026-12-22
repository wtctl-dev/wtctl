use std::fmt;
use std::io;

use serde::Serialize;

use super::error::Error;
use super::{config, git, skill};

#[derive(Serialize)]
pub(super) struct Init {
    config: String,
    created: bool,
    #[serde(flatten)]
    settings: Option<Settings>,
    #[serde(skip)]
    has_skill: bool,
}

/// What a new config holds.
#[derive(Serialize)]
struct Settings {
    project: String,
    base_branch: String,
    #[serde(skip)]
    reason: &'static str,
}

pub(super) async fn init(base_branch: Option<String>) -> Result<Init, Error> {
    let root = git::root().await?;
    if let Some(config) = wtctl_config::find(&root) {
        return existing(config.display().to_string(), base_branch.as_deref());
    }

    let (default, reason) = if let Some(name) = git::default_branch().await? {
        (name, "the default branch of origin")
    } else {
        let reason = "because git knows no default branch of origin";
        (git::USUAL_BRANCH.to_owned(), reason)
    };
    // On a branch from before the config, a new one would give the project a
    // second ID.
    for name in base_branch.iter().chain([&default]) {
        if let Some(config) = config::file_on_branch(name).await? {
            return existing(config, base_branch.as_deref());
        }
    }
    let (name, reason) = match &base_branch {
        Some(name) => (name.clone(), "as given"),
        None => (default, reason),
    };
    if !git::branch_exists(&name).await? {
        return Err(Error::BaseBranchNotFound { name });
    }

    let config = root.join(wtctl_config::NAME);
    match wtctl_config::create(&config, &name) {
        Ok(project) => Ok(Init {
            config: config.display().to_string(),
            created: true,
            settings: Some(Settings {
                project: project.to_string(),
                base_branch: name,
                reason,
            }),
            has_skill: skill::is_installed(),
        }),
        // Another `init` was faster.
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            existing(config.display().to_string(), base_branch.as_deref())
        }
        Err(source) => Err(Error::ConfigWriteFailed {
            path: config,
            source,
        }),
    }
}

fn existing(config: String, base_branch: Option<&str>) -> Result<Init, Error> {
    if base_branch.is_some() {
        return Err(Error::ConfigExists(format!(
            "there is a config already: {config}; edit `base_branch` in it to change the base branch"
        )));
    }
    Ok(Init {
        config,
        created: false,
        settings: None,
        has_skill: skill::is_installed(),
    })
}

impl fmt::Display for Init {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.settings {
            None => write!(f, "there is a config already: {}", self.config),
            Some(Settings {
                project,
                base_branch,
                reason,
            }) => write!(
                f,
                "created {}\n\
                 its project ID is {project}\n\
                 its base branch is {base_branch}, {reason}\n\
                 commit the file; every worktree follows the version that is committed on \
                 {base_branch}",
                self.config
            ),
        }?;
        if !self.has_skill {
            f.write_str("\nrun `wtctl skill install` to teach your coding agents to use wtctl")?;
        }
        Ok(())
    }
}
