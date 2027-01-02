use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use wtctl_config::Config;
use wtctl_model::{GeneratedValue, InUse, SetName, VariableName, VaultScope};

use super::about::AboutWorktree;
use super::args::Target;
use super::config::{self, InForce};
use super::error::Error;
use super::folder::{self, Claim};
use super::output::Warning;
use super::{client, git, resources};
use crate::orchestrator::{self, Missing, Resolved, Sources, VariablesError};
use crate::protocol::Asker;

#[derive(Serialize)]
pub(super) struct Env {
    environment: String,
    namespace: String,
    /// Without one, the variables have their default values.
    variant: Option<String>,
    variables: Vec<Variable>,
    /// The names of those that the config declares and that have no value.
    #[serde(skip)]
    not_set: Vec<String>,
    /// One for each variable without a value, and one when the environment is suspended.
    warnings: Vec<Warning>,
}

#[derive(Serialize)]
struct Variable {
    name: String,
    value: String,
}

impl Env {
    /// The variables of the set in the environment. `generated` are the values that the server
    /// made there.
    pub(super) async fn of(
        config: &Config,
        environment: &str,
        set: SetName<'_>,
        generated: Vec<GeneratedValue>,
    ) -> Result<Self, Error> {
        let mut env = Self {
            environment: environment.to_owned(),
            namespace: set.namespace.to_owned(),
            variant: set.variant.map(ToOwned::to_owned),
            variables: Vec::new(),
            not_set: Vec::new(),
            warnings: Vec::new(),
        };
        for (name, resolved) in resolve(config, environment, set, generated).await? {
            match resolved {
                Resolved::Value(value) => env.variables.push(Variable { name, value }),
                Resolved::Missing(reason) => {
                    let message = not_set(&set.variable(&name), &reason);
                    env.not_set.push(name.clone());
                    env.warnings.push(Warning { name, message });
                }
            }
        }
        Ok(env)
    }

    /// All that a program gets that is run in the worktree. Every variable that the config
    /// declares is among them, also those without a value.
    pub(super) fn for_program<'a>(
        &'a self,
        about: &'a AboutWorktree,
    ) -> impl Iterator<Item = (&'a str, Option<&'a OsStr>)> {
        let set = self.variables.iter();
        let set = set.map(|Variable { name, value }| (name.as_str(), Some(value.as_ref())));
        let not_set = self.not_set.iter();
        let not_set = not_set.map(|name| (name.as_str(), None));
        set.chain(not_set).chain(about.variables())
    }

    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The current worktree with the environment that it names, which the server need not know.
struct Attached {
    root: PathBuf,
    environment: String,
    in_force: InForce,
}

impl Attached {
    async fn find() -> Result<Self, Error> {
        let root = git::root().await?;
        let (environment, chosen) = match folder::read(&root)? {
            Claim::Environment { id, config } => (id, config),
            Claim::Copied => return Err(Error::WorktreeCopied { worktree: root }),
            Claim::NoEnvironment => return Err(Error::NotAttached { worktree: root }),
        };
        match config::in_force(&root, chosen.as_deref()).await {
            Ok(in_force) => Ok(Self {
                root,
                environment,
                in_force,
            }),
            Err(error) => {
                // Without an environment, the config does not matter.
                let known = client::find_environment(environment, Asker::OwnWorktree).await?;
                Err(if known.is_some() {
                    error
                } else {
                    Error::NotAttached { worktree: root }
                })
            }
        }
    }

    async fn env(&self, target: &Target) -> Result<Env, Error> {
        let config = &self.in_force.config;
        // This also finds out whether the server knows the environment. Without one,
        // it does not matter which namespace was meant, so this comes first.
        let generated = generated(&self.root, config, &self.environment).await?;
        let (namespace, variant) = (target.namespace.as_deref(), target.variant.as_deref());
        let set = self.in_force.set(&self.root, namespace, variant)?;
        Env::of(config, &self.environment, set, generated).await
    }
}

/// The variables of a namespace or of a variant.
pub(super) async fn env(target: Target) -> Result<Env, Error> {
    let attached = Attached::find().await?;
    let mut env = attached.env(&target).await?;
    if client::suspension(attached.environment).await?.is_some() {
        env.warnings.push(Warning {
            name: "environment".to_owned(),
            message: "the environment is suspended, so nothing may answer at the addresses in \
                      these variables; run `wtctl attach` to start it again"
                .to_owned(),
        });
    }
    Ok(env)
}

/// The same for a program that is about to run in the worktree, with what it is told about that.
/// When the environment is suspended, it is started first.
pub(super) async fn env_and_worktree(target: Target) -> Result<(Env, AboutWorktree), Error> {
    let attached = Attached::find().await?;
    // This comes first, so that nothing is started when somebody has mistyped a namespace.
    let mut env = attached.env(&target).await?;
    let Attached {
        root,
        environment,
        in_force,
    } = &attached;
    if let Some(warnings) = resources::resume(root, &in_force.config, environment).await? {
        // While this command waited for another one, `rotate` can have replaced a value.
        env = attached.env(&target).await?;
        env.warnings.extend(warnings);
    }
    let about = AboutWorktree::of(&attached.root, &attached.environment).await?;
    Ok((env, about))
}

/// The values that the server made in the environment of the worktree with this root. Those that
/// are missing are made.
pub(super) async fn generated(
    root: &Path,
    config: &Config,
    environment: &str,
) -> Result<Vec<GeneratedValue>, Error> {
    let wanted = orchestrator::wanted_values(config);
    let generated = client::make_values(environment.to_owned(), wanted, InUse::Keep, None);
    generated.await?.ok_or_else(|| Error::NotAttached {
        worktree: root.to_owned(),
    })
}

/// Why a program does not get the variable.
pub(super) fn not_set(variable: &VariableName, reason: &Missing) -> String {
    format!("{variable} is not set, because {reason}")
}

/// What each variable of the set comes to in the environment. `generated` are the values
/// that the server made there. Whoever gives variables to somebody has to use this, so that
/// everybody gets the same.
pub(super) async fn resolve(
    config: &Config,
    environment: &str,
    set: SetName<'_>,
    generated: Vec<GeneratedValue>,
) -> Result<BTreeMap<String, Resolved>, Error> {
    let needed = orchestrator::needed_from_vault(config, set);
    let vault = if needed.is_empty() {
        Vec::new()
    } else {
        let scope = VaultScope::Environment {
            id: environment.to_owned(),
            project: config.project.to_string(),
        };
        client::vault_values(scope, needed).await?
    };
    let outputs = if config.needs_outputs(set) {
        resources::outputs(environment).await?
    } else {
        BTreeMap::new()
    };
    let sources = Sources {
        environment,
        generated,
        vault,
        outputs,
        shell: |name: &str| std::env::var_os(name),
    };
    let resolved = orchestrator::variables(config, set, sources);
    resolved.map_err(|error| match error {
        VariablesError::NoValue(_) => client::wrong_answer(&error.to_string()),
        VariablesError::TooLong(_) => Error::VariableTooLong(error.to_string()),
    })
}

impl fmt::Display for Env {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines: Vec<_> = self
            .variables
            .iter()
            .map(|Variable { name, value }| format!("{name}={}", quoted(value)))
            .collect();
        f.write_str(&lines.join("\n"))
    }
}

/// Writes a value so that a POSIX shell reads it as one word. `=` is in quotes,
/// because zsh puts the path of the program `ls` in the place of `=ls`.
pub(super) fn quoted(value: &str) -> String {
    let is_plain = value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_./:@%+,-".contains(&b));
    if is_plain {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}
