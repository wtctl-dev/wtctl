//! Runs the steps of a hook, and says why one has not succeeded.

use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use wtctl_config::Config;
use wtctl_model::SetName;

use super::super::about::AboutWorktree;
use super::super::env::{self, Env};
use super::super::error::Error;
use super::super::output::{self, Warning};
use super::super::resources;
use super::HOOK;
use crate::orchestrator::{Hook, NamespaceHooks, Step};

const NEW_RESOURCES: &str = "WTCTL_NEW_RESOURCES";

/// Runs steps in a worktree that has an environment, or had one until now.
pub(super) struct Runner<'a> {
    root: &'a Path,
    config: &'a Config,
    environment: String,
    about: AboutWorktree,
}

/// A step that has not succeeded.
#[derive(Debug)]
pub(in crate::cli) struct FailedStep {
    hook: Hook,
    /// It starts at the root of the worktree.
    path: PathBuf,
    reason: Reason,
}

#[derive(Debug, thiserror::Error)]
enum Reason {
    #[error("cannot be started: its first line has to name its interpreter, as in `#!/bin/sh`")]
    NoInterpreter,
    #[error("cannot be started: {0}")]
    NotStarted(io::Error),
    #[error("failed with {0}")]
    Ended(ExitStatus),
}

impl<'a> Runner<'a> {
    pub(super) async fn of(
        root: &'a Path,
        config: &'a Config,
        environment: &str,
    ) -> Result<Self, Error> {
        Ok(Self {
            root,
            config,
            environment: environment.to_owned(),
            about: AboutWorktree::of(root, environment).await?,
        })
    }

    /// Starts the environment again when it is suspended, and returns the warnings about that.
    pub(super) async fn resume(&self) -> Result<Vec<Warning>, Error> {
        let resumed = resources::resume(self.root, self.config, &self.environment);
        Ok(resumed.await?.unwrap_or_default())
    }

    /// Runs the steps of one hook of a namespace as `wtctl exec` would, and stops at the first
    /// that fails.
    pub(super) async fn run_with_environment(
        &self,
        hook: Hook,
        hooks: &NamespaceHooks,
        new_resources: Option<&str>,
    ) -> Result<(), Error> {
        let mut steps = hooks.steps(hook).peekable();
        if steps.peek().is_none() {
            return Ok(());
        }
        // The outputs of the resources differ from one hook to the next.
        let generated = env::generated(self.root, self.config, &self.environment).await?;
        let set = SetName::default_of(&hooks.namespace);
        let env = Env::of(self.config, &self.environment, set, generated).await?;
        if hook == Hook::BeforeDestroy {
            // A step that deletes something must not do so elsewhere without a word. `attach` has
            // warnings of its own.
            output::warnings(env.warnings());
        }
        let new_resources = (NEW_RESOURCES, new_resources.map(OsStr::new));
        for step in steps {
            let variables = env.for_program(&self.about).chain([new_resources]);
            let ran = self.run(step, &hooks.folder, variables).await;
            ran.map_err(Error::HookFailed)?;
        }
        Ok(())
    }

    /// Runs a step with no more than what is still true without the environment.
    pub(super) async fn run_without_environment(
        &self,
        step: &Step,
        folder: &Path,
    ) -> Result<(), FailedStep> {
        self.run(step, folder, self.about.variables()).await
    }

    async fn run<'v>(
        &self,
        step: &Step,
        folder: &Path,
        variables: impl IntoIterator<Item = (&'v str, Option<&'v OsStr>)>,
    ) -> Result<(), FailedStep> {
        output::progress(&format!("running {}", step.path.display()));
        let program = self.root.join(&step.path);
        let hook = (HOOK, Some(OsStr::new(step.hook.as_str())));
        let variables = variables.into_iter().chain([hook]);
        let reason = match wtctl_exec::run_on_stderr(&program, folder, variables).await {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => Reason::Ended(status),
            Err(error) if wtctl_platform::is_unknown_program(&error) => Reason::NoInterpreter,
            Err(error) => Reason::NotStarted(error),
        };
        Err(FailedStep {
            hook: step.hook,
            path: step.path.clone(),
            reason,
        })
    }
}

impl FailedStep {
    pub(super) fn has_run(&self) -> bool {
        match self.reason {
            Reason::Ended(_) => true,
            Reason::NoInterpreter | Reason::NotStarted(_) => false,
        }
    }
}

impl fmt::Display for FailedStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { hook, path, reason } = self;
        let path = output::in_one_line(&path.display().to_string());
        let outcome = match hook {
            Hook::BeforeCreate | Hook::AfterCreate => {
                "the next `wtctl attach` starts again from the first step, so every step has to be \
                 safe to run twice"
            }
            Hook::BeforeDestroy => {
                "nothing was removed, and the next `wtctl detach` starts again from the first step"
            }
            Hook::AfterDestroy => {
                "the environment is gone, so `wtctl detach` does not run the step again"
            }
        };
        write!(f, "the step {path} {reason}; {outcome}")
    }
}
