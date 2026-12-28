//! Finds the hooks of a worktree, runs those that are due, and reports on them.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::Path;
use std::process::ExitStatus;

use serde::Serialize;
use wtctl_config::{Config, Problem};
use wtctl_model::{ResourceName, SetName};

use super::about::AboutWorktree;
use super::env::{self, Env};
use super::error::Error;
use super::{args, client, git, output};
use crate::orchestrator::{self, FoundHooks, Hook, Mistake, NamespaceHooks, Step};

/// Every step gets it. So a program that finds it knows that it runs in one.
const HOOK: &str = "WTCTL_HOOK";
const NEW_RESOURCES: &str = "WTCTL_NEW_RESOURCES";

/// A step as the output of a command names it.
#[derive(Debug, Serialize)]
pub(super) struct ListedStep {
    namespace: String,
    hook: Hook,
    /// It starts at the root of the worktree.
    step: String,
}

/// Why a step has not succeeded.
#[derive(Debug, thiserror::Error)]
pub(super) enum StepFailure {
    #[error("cannot be started: its first line has to name its interpreter, as in `#!/bin/sh`")]
    NoInterpreter,
    #[error("cannot be started: {0}")]
    NotStarted(io::Error),
    #[error("failed with {0}")]
    Ended(ExitStatus),
}

/// Fails when a step of a hook has run the command. `attach` would find the hooks due, and
/// start the same step again.
pub(super) fn refuse_inside() -> Result<(), Error> {
    match std::env::var_os(HOOK) {
        Some(hook) if !hook.is_empty() => Err(Error::InsideHook { variable: HOOK }),
        Some(_) | None => Ok(()),
    }
}

/// The hooks that the worktree has, unless they are not to run. A mistake in them is an error.
pub(super) fn find(
    root: &Path,
    config: &Config,
    flag: args::Hooks,
) -> Result<Vec<NamespaceHooks>, Error> {
    if flag.no_hooks {
        return Ok(Vec::new());
    }
    let FoundHooks {
        namespaces,
        mistakes,
    } = FoundHooks::find(root, config);
    require_none(mistakes)?;
    Ok(namespaces)
}

/// Every step of the worktree. Besides a mistake, it is an error when git ignores one, because
/// no other worktree would get it.
pub(super) async fn validate(root: &Path, config: &Config) -> Result<Vec<ListedStep>, Error> {
    let mut found = FoundHooks::find(root, config);
    let mut ignored = Vec::new();
    for (_, step) in found.steps() {
        let path = root.join(&step.path);
        if git::is_ignored(&path).await? {
            let message = "git ignores it, so no other worktree would have it; change \
                           `.gitignore`, and commit the step"
                .to_owned();
            ignored.push(Mistake { path, message });
        }
    }
    found.mistakes.extend(ignored);
    require_none(found.mistakes)?;
    Ok(list(&found.namespaces))
}

fn require_none(mistakes: Vec<Mistake>) -> Result<(), Error> {
    if mistakes.is_empty() {
        return Ok(());
    }
    let problems = mistakes
        .into_iter()
        .map(|Mistake { path, message }| Problem {
            file: path.display().to_string(),
            line: None,
            key: None,
            message,
            missing_variable: None,
        });
    Err(Error::HookInvalid(problems.collect()))
}

/// The namespaces whose create hooks are due, sorted by name. A worktree without an environment
/// has none. There is nothing when a mistake keeps them from running.
pub(super) async fn due(
    root: &Path,
    config: &Config,
    environment: Option<&str>,
    new: &BTreeSet<ResourceName>,
) -> Result<Option<Vec<String>>, Error> {
    let FoundHooks {
        namespaces,
        mistakes,
    } = FoundHooks::find(root, config);
    if !mistakes.is_empty() {
        return Ok(None);
    }
    let Some(environment) = environment else {
        return Ok(Some(Vec::new()));
    };
    let due = retain_due(namespaces, environment, new).await?.into_iter();
    let mut due: Vec<_> = due.map(|hooks| hooks.namespace).collect();
    due.sort();
    Ok(Some(due))
}

/// The server is asked only when there is a hook.
async fn retain_due(
    mut hooks: Vec<NamespaceHooks>,
    environment: &str,
    new: &BTreeSet<ResourceName>,
) -> Result<Vec<NamespaceHooks>, Error> {
    if !hooks.is_empty() {
        let finished = client::finished_hooks(environment.to_owned()).await?;
        hooks.retain(|hooks| hooks.are_due(&finished, new));
    }
    Ok(hooks)
}

fn list(namespaces: &[NamespaceHooks]) -> Vec<ListedStep> {
    let steps = orchestrator::steps_of(namespaces);
    let steps = steps.map(|(namespace, step)| ListedStep {
        namespace: namespace.to_owned(),
        hook: step.hook,
        step: step.path.display().to_string(),
    });
    steps.collect()
}

/// The create hooks that are due in a worktree. There is at least one step.
pub(super) struct CreateHooks<'a> {
    root: &'a Path,
    config: &'a Config,
    environment: String,
    about: AboutWorktree,
    namespaces: Vec<NamespaceHooks>,
    /// The resources that were created since the hooks last succeeded, and those that are about
    /// to be.
    new: BTreeSet<ResourceName>,
}

impl<'a> CreateHooks<'a> {
    /// There is nothing when none of `hooks` is due.
    pub(super) async fn due(
        hooks: Vec<NamespaceHooks>,
        root: &'a Path,
        config: &'a Config,
        environment: &str,
        new: BTreeSet<ResourceName>,
    ) -> Result<Option<Self>, Error> {
        let namespaces = retain_due(hooks, environment, &new).await?;
        if namespaces.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            root,
            config,
            environment: environment.to_owned(),
            about: AboutWorktree::of(root, environment).await?,
            namespaces,
            new,
        }))
    }

    pub(super) async fn before_create(&self) -> Result<(), Error> {
        for hooks in &self.namespaces {
            if hooks.steps(Hook::BeforeCreate).next().is_none() {
                continue;
            }
            // A new resource makes them due, but it is not recorded yet. If a step fails and the
            // config then no longer asks for the resource, nothing else would tell.
            let (environment, namespace) = (self.environment.clone(), hooks.namespace.clone());
            client::begin_hooks(environment, namespace).await?;
            self.run(Hook::BeforeCreate, hooks, None).await?;
        }
        Ok(())
    }

    /// The hooks of a namespace are no longer due once its last step has succeeded, also when
    /// one of another namespace then fails.
    pub(super) async fn after_create(&self) -> Result<(), Error> {
        for hooks in &self.namespaces {
            let new = self.new.iter();
            let new = new.filter(|name| name.namespace == hooks.namespace);
            let new: Vec<_> = new.cloned().collect();
            let names: Vec<_> = new.iter().map(|name| name.name.as_str()).collect();
            let names = names.join(" ");
            self.run(Hook::AfterCreate, hooks, Some(&names)).await?;

            let namespace = hooks.namespace.clone();
            client::finish_hooks(self.environment.clone(), namespace, new).await?;
        }
        Ok(())
    }

    /// Every step, once all of them have run.
    pub(super) fn list(&self) -> Vec<ListedStep> {
        list(&self.namespaces)
    }

    /// Runs the steps of one hook of a namespace, and stops at the first that fails.
    async fn run(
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
        let only_here = [
            (HOOK, Some(OsStr::new(hook.as_str()))),
            (NEW_RESOURCES, new_resources.map(OsStr::new)),
        ];
        for step in steps {
            let variables = env.for_program(&self.about).chain(only_here);
            self.run_step(step, &hooks.folder, variables).await?;
        }
        Ok(())
    }

    async fn run_step<'v>(
        &self,
        step: &Step,
        folder: &Path,
        variables: impl Iterator<Item = (&'v str, Option<&'v OsStr>)>,
    ) -> Result<(), Error> {
        output::progress(&format!("running {}", step.path.display()));
        let program = self.root.join(&step.path);
        let reason = match wtctl_exec::run_on_stderr(&program, folder, variables).await {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => StepFailure::Ended(status),
            Err(error) if wtctl_platform::is_unknown_program(&error) => StepFailure::NoInterpreter,
            Err(error) => StepFailure::NotStarted(error),
        };
        Err(Error::HookFailed {
            step: step.path.clone(),
            reason,
        })
    }
}

impl fmt::Display for ListedStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            namespace,
            hook,
            step,
        } = self;
        let (hook, step) = (hook.as_str(), output::in_one_line(step));
        write!(f, "namespace {namespace} has the {hook} step {step}")
    }
}
