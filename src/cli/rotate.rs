use std::collections::BTreeSet;
use std::fmt;

use serde::Serialize;
use wtctl_model::{Rotation, Scope, VariableName};

use super::config::{self, InForce};
use super::error::Error;
use super::state::State;
use super::{args, client, git, resources};
use crate::orchestrator;

#[derive(Serialize)]
pub(super) struct Rotate {
    environment: String,
    /// What was to be rotated.
    #[serde(skip)]
    scope: Scope,
    #[serde(flatten)]
    rotation: Rotation,
}

pub(super) async fn rotate(args: args::Rotate) -> Result<Rotate, Error> {
    let root = git::root().await?;
    let (environment, chosen) = State::of(&root).await?.attached(&root)?;
    let in_force = config::in_force(&root, chosen.as_deref()).await?;
    let scope = scope(args, &in_force)?;
    let wanted = orchestrator::wanted_values(&in_force.config);

    // The server is not asked to rotate first: when that request is sent twice,
    // the second answer no longer tells that there was a value.
    let made = client::values(environment.clone()).await?;
    let made = made.iter().map(|value| &value.variable);
    let generated = wanted.iter().map(|w| &w.variable).chain(made).collect();
    check(&scope, &generated, &in_force)?;

    let rotation = resources::rotate(in_force.config, &environment, &scope).await?;
    Ok(Rotate {
        environment,
        scope,
        rotation,
    })
}

/// What the command line asks to rotate.
fn scope(args: args::Rotate, in_force: &InForce) -> Result<Scope, Error> {
    let args::Rotate {
        name,
        namespace,
        all,
    } = args;
    if all {
        return Ok(Scope::Environment);
    }
    let namespace = match namespace {
        Some(namespace) => namespace,
        None => in_force.root_namespace()?.to_owned(),
    };
    Ok(match name {
        Some(name) => Scope::Variable(VariableName { namespace, name }),
        None => Scope::Namespace(namespace),
    })
}

/// Finds out whether what is to be rotated exists. `generated` are the variables
/// that have a generated value, or are to get one. Their namespace can be missing
/// in the config, when it was taken out.
fn check(
    scope: &Scope,
    generated: &BTreeSet<&VariableName>,
    in_force: &InForce,
) -> Result<(), Error> {
    let (namespace, variable) = match scope {
        Scope::Environment => return Ok(()),
        Scope::Namespace(namespace) => (namespace, None),
        Scope::Variable(variable) => (&variable.namespace, Some(variable)),
    };
    let of_namespace: Vec<_> = generated
        .iter()
        .filter(|name| name.namespace == *namespace)
        .map(|name| name.name.as_str())
        .collect();
    let declared = in_force.config.namespaces.get(namespace);
    if declared.is_none() && of_namespace.is_empty() {
        return Err(in_force.no_such_namespace(namespace));
    }
    let Some(variable) = variable.filter(|variable| !generated.contains(variable)) else {
        return Ok(());
    };

    // It names no file, because an included namespace is not in the root config.
    let mut message = if declared.is_some_and(|n| n.variables.contains_key(&variable.name)) {
        format!("the value of {variable} is fixed in the config")
    } else {
        format!("there is no variable {variable} in the config")
    };
    if !of_namespace.is_empty() {
        message.push_str("; in this namespace, these can be rotated: ");
        message.push_str(&of_namespace.join(", "));
    }
    Err(Error::NotGenerated(message))
}

fn list(names: &[impl ToString]) -> String {
    let names: Vec<_> = names.iter().map(ToString::to_string).collect();
    names.join(", ")
}

impl fmt::Display for Rotate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            environment,
            scope,
            rotation:
                Rotation {
                    rotated,
                    removed,
                    renewed,
                },
        } = self;
        if rotated.is_empty() && removed.is_empty() && renewed.is_empty() {
            match scope {
                Scope::Environment => write!(f, "environment {environment}"),
                Scope::Namespace(namespace) => write!(f, "namespace {namespace}"),
                Scope::Variable(variable) => write!(f, "{variable}"),
            }?;
            return f.write_str(" has no generated value to rotate");
        }
        if !rotated.is_empty() {
            writeln!(f, "rotated in environment {environment}: {}", list(rotated))?;
        }
        if !removed.is_empty() {
            writeln!(
                f,
                "removed from environment {environment}: {}",
                list(removed)
            )?;
        }
        if !renewed.is_empty() {
            let renewed = list(renewed);
            writeln!(
                f,
                "gave new values to resources of environment {environment}: {renewed}"
            )?;
        }
        f.write_str("running programs keep the old values until they are started again")
    }
}
