//! Finds the hooks of a worktree, runs them, and reports on them.

mod create;
mod destroy;
mod steps;

use std::fmt;
use std::path::Path;

use serde::Serialize;
use wtctl_config::{Config, Problem};

use super::error::Error;
use super::{args, git, output};
use crate::orchestrator::{FoundHooks, Hook, Mistake, NamespaceHooks, Step};
pub(super) use create::{CreateHooks, due};
pub(super) use destroy::{DestroyHooks, FoundDestroyHooks};
pub(super) use steps::FailedStep;

/// Every step gets it. So a program that finds it knows that it runs in one.
const HOOK: &str = "WTCTL_HOOK";

/// A step as the output of a command names it.
#[derive(Debug, Serialize)]
pub(super) struct ListedStep {
    namespace: String,
    hook: Hook,
    /// It starts at the root of the worktree.
    step: String,
}

/// Fails when a step of a hook has run the command. `attach` would find the hooks due, and
/// start the same step again.
pub(super) fn refuse_inside() -> Result<(), Error> {
    match std::env::var_os(HOOK) {
        Some(hook) if !hook.is_empty() => Err(Error::InsideHook { variable: HOOK }),
        Some(_) | None => Ok(()),
    }
}

/// The create hooks that the worktree has, unless they are not to run. A mistake in any hook is an
/// error.
pub(super) fn find(
    root: &Path,
    config: &Config,
    flag: args::Hooks,
) -> Result<Vec<NamespaceHooks>, Error> {
    if flag.no_hooks {
        return Ok(Vec::new());
    }
    let found = FoundHooks::find(root, config);
    require_none(found.mistakes)?;
    Ok(found.create)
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
    let steps = found.steps();
    let steps = steps.map(|(namespace, step)| ListedStep::of(namespace, step));
    let steps = steps.collect();
    found.mistakes.extend(ignored);
    require_none(found.mistakes)?;
    Ok(steps)
}

fn has_steps(namespaces: &[NamespaceHooks], hook: Hook) -> bool {
    let mut steps = namespaces.iter().flat_map(|hooks| hooks.steps(hook));
    steps.next().is_some()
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

impl ListedStep {
    fn of(namespace: &str, step: &Step) -> Self {
        Self {
            namespace: namespace.to_owned(),
            hook: step.hook,
            step: step.path.display().to_string(),
        }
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
