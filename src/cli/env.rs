use std::fmt;
use std::path::Path;

use serde::Serialize;
use wtctl_config::Config;

use super::config::{self, InForce};
use super::error::Error;
use super::folder::{self, Claim};
use super::{client, git};
use crate::orchestrator::{self, Resolved, VariablesError};
use crate::protocol::Request;

#[derive(Serialize)]
pub(super) struct Env {
    environment: String,
    namespace: String,
    variables: Vec<Variable>,
    #[serde(rename = "warnings")]
    not_set: Vec<NotSet>,
}

#[derive(Serialize)]
struct Variable {
    name: String,
    value: String,
}

/// A variable that the config declares and that has no value, with the warning
/// about it.
#[derive(Serialize)]
pub(super) struct NotSet {
    name: String,
    message: String,
}

impl Env {
    /// Every variable that the config declares, also those without a value.
    pub(super) fn variables(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        let set = self.variables.iter();
        let set = set.map(|Variable { name, value }| (name.as_str(), Some(value.as_str())));
        let not_set = self.not_set.iter();
        set.chain(not_set.map(|variable| (variable.name.as_str(), None)))
    }

    pub(super) fn warnings(&self) -> &[NotSet] {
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
            let request = Request::FindEnvironment { environment };
            let is_known = !client::environments(request).await?.is_empty();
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
    let Some(generated) = client::make_values(environment.clone(), wanted).await? else {
        return Err(Error::NotAttached { worktree: root });
    };
    let found = if let Some(name) = &namespace {
        config.namespaces.get_key_value(name)
    } else {
        let folder = git::folder().await?;
        if let Some(file) = config.not_included(&root, &folder) {
            return Err(not_included(&file, &in_force));
        }
        config.namespace_of(&folder)
    };
    let Some((name, _)) = found else {
        return Err(not_found(namespace.as_deref(), &in_force));
    };
    let shell = |name: &str| std::env::var_os(name);
    let resolved = orchestrator::variables(config, name, &environment, generated, shell);
    let resolved = resolved.map_err(|error| match error {
        VariablesError::NoValue(_) => client::wrong_answer(&error.to_string()),
        VariablesError::TooLong(_) => Error::VariableTooLong(error.to_string()),
    })?;
    let mut env = Env {
        environment,
        namespace: name.clone(),
        variables: Vec::new(),
        not_set: Vec::new(),
    };
    for (name, resolved) in resolved {
        match resolved {
            Resolved::Value(value) => env.variables.push(Variable { name, value }),
            Resolved::Missing(reason) => {
                let message = format!("{}.{name} is not set, because {reason}", env.namespace);
                env.not_set.push(NotSet { name, message });
            }
        }
    }
    Ok(env)
}

fn not_included(file: &Path, in_force: &InForce) -> Error {
    let root = &in_force.config.file;
    // The two forms do not go together, so the advice has to keep to the one
    // that the project has.
    let advice = if in_force.config.has_include() {
        format!("add its folder to `include` in {root}")
    } else {
        format!(
            "delete it and put its settings into `namespaces` in {root}, which does not use \
             `include`"
        )
    };
    Error::NamespaceNotFound(format!(
        "{} is not part of the project; {advice}{}, or choose a namespace with \
         `--namespace <name>`",
        file.display(),
        other_config(in_force)
    ))
}

/// There is no namespace `name`, or none for the current folder.
pub(super) fn not_found(name: Option<&str>, in_force: &InForce) -> Error {
    let Config {
        file, namespaces, ..
    } = &in_force.config;
    let names: Vec<_> = namespaces.keys().map(String::as_str).collect();
    let names = names.join(", ");
    Error::NamespaceNotFound(match name {
        Some(name) => format!("there is no namespace `{name}`; {file} has: {names}"),
        None => format!(
            "this folder is in no namespace; choose one with `--namespace <name>`{}; \
             {file} has: {names}",
            other_config(in_force)
        ),
    })
}

/// What to do about an app that only the branch of this worktree has.
fn other_config(in_force: &InForce) -> String {
    in_force.branch.as_ref().map_or_default(|branch| {
        format!(
            ", or, until that is on the base branch `{branch}`, use the config of this worktree \
             with `wtctl attach --config <file>`"
        )
    })
}

impl fmt::Display for NotSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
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
