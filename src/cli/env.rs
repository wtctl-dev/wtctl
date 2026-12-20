use std::fmt;

use serde::Serialize;
use wtctl_config::Config;

use super::error::Error;
use super::git;
use super::state::State;

#[derive(Serialize)]
pub(super) struct Env {
    environment: String,
    namespace: String,
    variables: Vec<Variable>,
}

#[derive(Serialize)]
struct Variable {
    name: String,
    value: String,
}

pub(super) async fn env(namespace: Option<String>) -> Result<Env, Error> {
    let root = git::root().await?;
    let environment = match State::of(&root).await? {
        State::Attached(environment) => environment,
        State::Copied => return Err(Error::WorktreeCopied { worktree: root }),
        State::NotAttached | State::Unknown => return Err(Error::NotAttached { worktree: root }),
    };
    let config = wtctl_config::read(&root)?;
    let found = if let Some(name) = &namespace {
        config.namespaces.get_key_value(name)
    } else {
        config.namespace_of(&git::folder().await?)
    };
    let Some((name, found)) = found else {
        return Err(not_found(namespace.as_deref(), &config));
    };
    let variables = found.variables.iter().map(|(name, value)| Variable {
        name: name.clone(),
        value: value.clone(),
    });
    Ok(Env {
        environment,
        namespace: name.clone(),
        variables: variables.collect(),
    })
}

fn not_found(name: Option<&str>, config: &Config) -> Error {
    let names: Vec<_> = config.namespaces.keys().map(String::as_str).collect();
    let names = names.join(", ");
    Error::NamespaceNotFound(match name {
        Some(name) => format!("there is no namespace `{name}`; the config has: {names}"),
        None => format!(
            "this folder is in no namespace; choose one with `--namespace <name>`; \
             the config has: {names}"
        ),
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
