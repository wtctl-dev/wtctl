use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;
use wtctl_config::Config;
use wtctl_model::{GeneratedValue, InUse, VaultScope};

use super::config;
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
    variables: Vec<Variable>,
    /// One for each variable that the config declares and that has no value.
    #[serde(rename = "warnings")]
    not_set: Vec<Warning>,
}

#[derive(Serialize)]
struct Variable {
    name: String,
    value: String,
}

impl Env {
    /// Every variable that the config declares, also those without a value.
    pub(super) fn variables(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        let set = self.variables.iter();
        let set = set.map(|Variable { name, value }| (name.as_str(), Some(value.as_str())));
        let not_set = self.not_set.iter();
        set.chain(not_set.map(|variable| (variable.name.as_str(), None)))
    }

    pub(super) fn warnings(&self) -> &[Warning] {
        &self.not_set
    }
}

/// The variables of a namespace, for every command that gives them to somebody.
pub(super) async fn env(namespace: Option<String>) -> Result<Env, Error> {
    let root = git::root().await?;
    let (environment, chosen) = match folder::read(&root)? {
        Claim::Environment { id, config } => (id, config),
        Claim::Copied => return Err(Error::WorktreeCopied { worktree: root }),
        Claim::NoEnvironment => return Err(Error::NotAttached { worktree: root }),
    };
    let in_force = match config::in_force(&root, chosen.as_deref()).await {
        Ok(in_force) => in_force,
        Err(error) => {
            // Without an environment, the config does not matter.
            let is_known = client::find_environment(environment, Asker::OwnWorktree).await?;
            return Err(if is_known {
                error
            } else {
                Error::NotAttached { worktree: root }
            });
        }
    };
    let config = &in_force.config;
    // This also finds out whether the server knows the environment. Without one,
    // it does not matter which namespace was meant, so this comes first.
    let wanted = orchestrator::wanted_values(config);
    let generated = client::make_values(environment.clone(), wanted, InUse::Keep, None);
    let Some(generated) = generated.await? else {
        return Err(Error::NotAttached { worktree: root });
    };
    let name = match &namespace {
        None => in_force.root_namespace()?,
        Some(name) if config.namespaces.contains_key(name) => name,
        Some(name) => return Err(in_force.no_such_namespace(name)),
    };
    let resolved = resolve(config, &environment, name, generated).await?;
    let mut env = Env {
        environment,
        namespace: name.to_owned(),
        variables: Vec::new(),
        not_set: Vec::new(),
    };
    for (name, resolved) in resolved {
        match resolved {
            Resolved::Value(value) => env.variables.push(Variable { name, value }),
            Resolved::Missing(reason) => {
                let message = not_set(&env.namespace, &name, &reason);
                env.not_set.push(Warning { name, message });
            }
        }
    }
    Ok(env)
}

/// Why a program does not get the variable `name` of `namespace`.
pub(super) fn not_set(namespace: &str, name: &str, reason: &Missing) -> String {
    format!("{namespace}.{name} is not set, because {reason}")
}

/// What each variable of the namespace comes to in the environment. `generated` are the values
/// that the server made there. Whoever gives variables to somebody has to use this, so that
/// everybody gets the same.
pub(super) async fn resolve(
    config: &Config,
    environment: &str,
    namespace: &str,
    generated: Vec<GeneratedValue>,
) -> Result<BTreeMap<String, Resolved>, Error> {
    let needed = orchestrator::needed_from_vault(config, namespace);
    let vault = if needed.is_empty() {
        Vec::new()
    } else {
        let scope = VaultScope::Environment {
            id: environment.to_owned(),
            project: config.project.to_string(),
        };
        client::vault_values(scope, needed).await?
    };
    let outputs = if config.needs_outputs(namespace) {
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
    let resolved = orchestrator::variables(config, namespace, sources);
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
fn quoted(value: &str) -> String {
    let is_plain = value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_./:@%+,-".contains(&b));
    if is_plain {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}
