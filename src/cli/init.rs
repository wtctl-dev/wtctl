use std::fmt;
use std::io;
use std::path::Path;

use serde::Serialize;

use super::error::Error;
use super::output::Warning;
use super::{config, git, skill};
use crate::orchestrator::{
    AgentFile, AgentFiles, NotCreated, NotInstructed, create_hook_folders, instruct_agents,
};

#[derive(Serialize)]
pub(super) struct Init {
    config: String,
    created: bool,
    #[serde(flatten)]
    settings: Option<Settings>,
    /// The files that tell coding agents to use wtctl from now on.
    agent_files: Vec<String>,
    warnings: Vec<Warning>,
    #[serde(skip)]
    has_skill: bool,
}

/// What a new config holds.
#[derive(Serialize)]
struct Settings {
    project: String,
    base_branch: String,
    /// They are in the order in which the hooks run.
    hook_folders: Vec<String>,
    #[serde(skip)]
    reason: &'static str,
}

pub(super) async fn init(
    base_branch: Option<String>,
    no_agent_instructions: bool,
) -> Result<Init, Error> {
    let root = git::root().await?;
    let mut init = create_config(&root, base_branch).await?;
    // Without a config in the worktree, the branch is from before the config, and the instruction
    // would come before what it is about.
    if !no_agent_instructions && wtctl_config::find(&root).is_some() {
        let ignored = ignored_agent_files(&root).await;
        init.add(&instruct_agents(&root, &ignored));
        init.warn_of_ignored(&root, &ignored);
    }
    Ok(init)
}

async fn ignored_agent_files(root: &Path) -> Vec<AgentFile> {
    let mut ignored = Vec::new();
    for file in AgentFile::ALL {
        // Git cannot tell when the folder of the file is missing or a link, and then nothing is
        // written there anyway.
        if let Ok(true) = git::is_ignored(&root.join(file.path())).await {
            ignored.push(file);
        }
    }
    ignored
}

/// Creates the config and the folders of the hooks, unless the project has a config.
async fn create_config(root: &Path, base_branch: Option<String>) -> Result<Init, Error> {
    if let Some(config) = wtctl_config::find(root) {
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

    // The config comes last. With one, the next `init` would not create a folder that is missing.
    let hook_folders = create_hook_folders(root)?;
    let config = root.join(wtctl_config::NAME);
    match wtctl_config::create(&config, &name) {
        Ok(project) => Ok(Init {
            config: config.display().to_string(),
            created: true,
            settings: Some(Settings {
                project: project.to_string(),
                base_branch: name,
                hook_folders: hook_folders
                    .iter()
                    .map(|folder| folder.display().to_string())
                    .collect(),
                reason,
            }),
            agent_files: Vec::new(),
            warnings: Vec::new(),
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

impl From<NotCreated> for Error {
    fn from(NotCreated { path, source }: NotCreated) -> Self {
        Self::ConfigWriteFailed { path, source }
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
        agent_files: Vec::new(),
        warnings: Vec::new(),
        has_skill: skill::is_installed(),
    })
}

impl Init {
    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    fn add(&mut self, AgentFiles { changed, failed }: &AgentFiles) {
        let changed = changed.iter().map(|file| file.display().to_string());
        self.agent_files.extend(changed);
        self.warnings.extend(failed.iter().map(Warning::from));
    }

    /// Names each file that was changed and that a commit leaves out.
    fn warn_of_ignored(&mut self, root: &Path, ignored: &[AgentFile]) {
        let ignored = ignored.iter().map(|file| root.join(file.path()));
        let ignored = ignored.map(|file| file.display().to_string());
        let changed = ignored.filter(|file| self.agent_files.contains(file));
        self.warnings.extend(changed.map(|name| Warning {
            message: format!(
                "git ignores {name}, so no other worktree gets the instruction in it; let git \
                 track it, and commit it"
            ),
            name,
        }));
    }

    /// Whether there is an instruction file to commit. There is a warning for one that git ignores.
    fn has_agent_file_to_commit(&self) -> bool {
        let mut files = self.agent_files.iter();
        files.any(|file| self.warnings.iter().all(|warning| warning.name != *file))
    }
}

impl From<&NotInstructed> for Warning {
    fn from(NotInstructed { path, source }: &NotInstructed) -> Self {
        let name = path.display().to_string();
        let message = format!("cannot add the instruction for coding agents to {name}: {source}");
        Self { name, message }
    }
}

impl fmt::Display for Init {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.settings {
            None => write!(f, "there is a config already: {}", self.config),
            Some(Settings {
                project,
                base_branch,
                hook_folders,
                reason,
            }) => write!(
                f,
                "created {}\n\
                 its project ID is {project}\n\
                 its base branch is {base_branch}, {reason}\n\
                 the folders of its hooks are:\n  {}\n\
                 commit the config and these folders; every worktree follows the config that is \
                 committed on {base_branch}",
                self.config,
                hook_folders.join("\n  ")
            ),
        }?;
        if !self.agent_files.is_empty() {
            write!(
                f,
                "\nadded an instruction for coding agents to:\n  {}",
                self.agent_files.join("\n  ")
            )?;
        }
        if self.has_agent_file_to_commit() {
            f.write_str("\ncommit it too; an agent sees it in every worktree whose branch has it")?;
        }
        if !self.has_skill {
            f.write_str("\nrun `wtctl skill install` to teach your coding agents to use wtctl")?;
        }
        Ok(())
    }
}
