//! The create hooks of a worktree: which are due, and running them around the creation of the
//! resources.

use std::collections::BTreeSet;
use std::path::Path;

use wtctl_config::Config;
use wtctl_model::ResourceName;

use super::super::client;
use super::super::error::Error;
use super::super::output::Warning;
use super::super::resources;
use super::steps::Runner;
use super::{ListedStep, has_steps};
use crate::orchestrator::{self, FoundHooks, Hook, NamespaceHooks};

/// The namespaces whose create hooks are due, sorted by name. A worktree without an environment
/// has none. There is nothing when a mistake keeps them from running.
pub(in crate::cli) async fn due(
    root: &Path,
    config: &Config,
    environment: Option<&str>,
    new: &BTreeSet<ResourceName>,
) -> Result<Option<Vec<String>>, Error> {
    let found = FoundHooks::find(root, config);
    if !found.mistakes.is_empty() {
        return Ok(None);
    }
    let Some(environment) = environment else {
        return Ok(Some(Vec::new()));
    };
    let due = retain_due(found.create, environment, new)
        .await?
        .into_iter();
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

/// The create hooks that are due in a worktree. There is at least one step.
pub(in crate::cli) struct CreateHooks<'a> {
    runner: Runner<'a>,
    environment: String,
    namespaces: Vec<NamespaceHooks>,
    /// The resources that were created since the hooks last succeeded, and those that are about
    /// to be.
    new: BTreeSet<ResourceName>,
}

impl<'a> CreateHooks<'a> {
    /// There is nothing when none of `hooks` is due.
    pub(in crate::cli) async fn due(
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
            runner: Runner::of(root, config, environment).await?,
            environment: environment.to_owned(),
            namespaces,
            new,
        }))
    }

    /// Whether there is a step to run before the resources are created.
    pub(in crate::cli) fn has_before_create(&self) -> bool {
        has_steps(&self.namespaces, Hook::BeforeCreate)
    }

    /// A step can need a resource that was there before. So a suspended environment is started
    /// first, and a warning is added when that fails.
    pub(in crate::cli) async fn before_create(
        &self,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self.runner.resume().await {
            // `attach` finishes those that it warns about.
            Ok(_) => {}
            // It can be the very thing that `attach` is about to put right.
            Err(error @ Error::ResourceFailed(_)) => {
                warnings.push(resources::not_started_first(&error));
            }
            Err(error) => return Err(error),
        }
        for hooks in &self.namespaces {
            if hooks.steps(Hook::BeforeCreate).next().is_none() {
                continue;
            }
            // A new resource makes them due, but it is not recorded yet. If a step fails and the
            // config then no longer asks for the resource, nothing else would tell.
            let (environment, namespace) = (self.environment.clone(), hooks.namespace.clone());
            client::begin_hooks(environment, namespace).await?;
            let hook = Hook::BeforeCreate;
            self.runner.run_with_environment(hook, hooks, None).await?;
        }
        Ok(())
    }

    /// The hooks of a namespace are no longer due once its last step has succeeded, also when
    /// one of another namespace then fails.
    pub(in crate::cli) async fn after_create(&self) -> Result<(), Error> {
        for hooks in &self.namespaces {
            let new = self.new.iter();
            let new = new.filter(|name| name.namespace == hooks.namespace);
            let new: Vec<_> = new.cloned().collect();
            let names: Vec<_> = new.iter().map(|name| name.name.as_str()).collect();
            let names = names.join(" ");
            let ran = self
                .runner
                .run_with_environment(Hook::AfterCreate, hooks, Some(&names));
            ran.await?;

            let namespace = hooks.namespace.clone();
            client::finish_hooks(self.environment.clone(), namespace, new).await?;
        }
        Ok(())
    }

    /// Every step, once all of them have run.
    pub(in crate::cli) fn list(&self) -> Vec<ListedStep> {
        let steps = orchestrator::steps_of(&self.namespaces);
        let steps = steps.map(|(namespace, step)| ListedStep::of(namespace, step));
        steps.collect()
    }
}
