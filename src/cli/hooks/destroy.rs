//! The destroy hooks of a worktree: finding them before anything changes, and running them around
//! the removal of the environment.

use std::path::Path;

use wtctl_config::Config;

use super::super::args;
use super::super::config::{self, InForce};
use super::super::error::Error;
use super::super::git;
use super::super::output::{self, Warning};
use super::steps::{FailedStep, Runner};
use super::{ListedStep, has_steps, require_none};
use crate::orchestrator::{self, FoundHooks, Hook, NamespaceHooks};

/// The destroy hooks that a worktree has, with the config that their steps get variables from.
/// There is at least one step.
pub(in crate::cli) struct FoundDestroyHooks {
    config: Config,
    /// They are in the order in which they run.
    namespaces: Vec<NamespaceHooks>,
}

impl FoundDestroyHooks {
    /// There is nothing when it has none, or when they are not to run. `chosen` is the config that
    /// was chosen for the worktree. One that cannot be used is an error only when there is a hook
    /// that needs it.
    pub(in crate::cli) async fn find(
        root: &Path,
        chosen: Option<&Path>,
        flag: args::Hooks,
    ) -> Result<Option<Self>, Error> {
        if flag.no_hooks {
            return Ok(None);
        }
        let found = Self::in_worktree(root, chosen).await;
        found.map_err(Error::or_without_hooks)
    }

    async fn in_worktree(root: &Path, chosen: Option<&Path>) -> Result<Option<Self>, Error> {
        let config = match config::in_force(root, chosen).await {
            Ok(InForce { config, .. }) => config,
            Err(error) => {
                let files = git::files_like(root, &orchestrator::hook_files()).await?;
                // The environment would be gone, and the hooks could never run.
                return if orchestrator::has_destroy_hooks(root, &files) {
                    Err(error)
                } else {
                    Ok(None)
                };
            }
        };
        let found = FoundHooks::find_destroy(root, &config);
        require_none(found.mistakes)?;
        let namespaces = found.destroy;
        Ok((!namespaces.is_empty()).then_some(Self { config, namespaces }))
    }
}

/// The destroy hooks of a worktree whose environment is about to be removed.
pub(in crate::cli) struct DestroyHooks<'a> {
    runner: Runner<'a>,
    namespaces: &'a [NamespaceHooks],
    /// The steps that have run, in this order.
    ran: Vec<ListedStep>,
}

impl<'a> DestroyHooks<'a> {
    pub(in crate::cli) async fn of(
        found: &'a FoundDestroyHooks,
        root: &'a Path,
        environment: &str,
    ) -> Result<Self, Error> {
        let runner = Runner::of(root, &found.config, environment).await;
        Ok(Self {
            runner: runner.map_err(Error::or_without_hooks)?,
            namespaces: &found.namespaces,
            ran: Vec::new(),
        })
    }

    /// Stops at the first step that fails. Nothing may be removed then. A step can need any
    /// resource, so a suspended environment is started first.
    pub(in crate::cli) async fn before_destroy(&mut self) -> Result<(), Error> {
        if has_steps(self.namespaces, Hook::BeforeDestroy) {
            let resumed = self.runner.resume().await;
            let warnings = resumed.map_err(or_without_hooks)?;
            output::warnings(&warnings);
        }
        for hooks in self.namespaces {
            let hook = Hook::BeforeDestroy;
            let ran = self.runner.run_with_environment(hook, hooks, None).await;
            ran.map_err(or_without_hooks)?;
            let steps = hooks.steps(hook);
            self.ran
                .extend(steps.map(|step| ListedStep::of(&hooks.namespace, step)));
        }
        Ok(())
    }

    /// Call it when the environment is gone. A step that fails stops only those of its namespace,
    /// and adds a warning. It returns the steps of both hooks that have run.
    pub(in crate::cli) async fn after_destroy(
        mut self,
        warnings: &mut Vec<Warning>,
    ) -> Vec<ListedStep> {
        for hooks in self.namespaces {
            for step in hooks.steps(Hook::AfterDestroy) {
                let ran = self.runner.run_without_environment(step, &hooks.folder);
                let failed = ran.await.err();
                if failed.as_ref().is_none_or(FailedStep::has_run) {
                    self.ran.push(ListedStep::of(&hooks.namespace, step));
                }
                if let Some(failed) = failed {
                    warnings.push(Warning {
                        name: step.path.display().to_string(),
                        message: failed.to_string(),
                    });
                    break;
                }
            }
        }
        self.ran
    }
}

/// The same failure. When `wtctl detach` would get past it without the hooks, it says so. The server
/// and an environment are needed all the same.
fn or_without_hooks(error: Error) -> Error {
    let is_about_hooks = matches!(
        error,
        Error::HookFailed(_)
            | Error::ResourceFailed(_)
            | Error::VariableTooLong(_)
            | Error::NoFreePort
    );
    if is_about_hooks {
        error.or_without_hooks()
    } else {
        error
    }
}
