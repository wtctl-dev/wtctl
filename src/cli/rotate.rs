use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use serde::Serialize;
use wtctl_model::{Rotation, Scope, VariableName};

use super::config::{self, InForce};
use super::env_files::{self, EnvFile, EnvFiles};
use super::error::Error;
use super::output::Warning;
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
    /// They are sorted by path.
    env_files: Vec<EnvFile>,
    /// One for each variable that is not in an env file, and one for each resource that is still
    /// stopped. They are sorted by name.
    warnings: Vec<Warning>,
}

impl Rotate {
    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub(super) async fn rotate(args: args::Rotate) -> Result<Rotate, Error> {
    let root = git::root().await?;
    let (environment, chosen) = State::of(&root).await?.attached(&root)?;
    let in_force = config::in_force(&root, chosen.as_deref()).await?;
    let scope = scope(args, &root, &in_force)?;
    let wanted = orchestrator::wanted_values(&in_force.config);

    // The server is not asked to rotate first: when that request is sent twice,
    // the second answer no longer tells that there was a value.
    let made = client::values(environment.clone()).await?;
    let made = made.iter().map(|value| &value.variable);
    let generated = wanted.iter().map(|w| &w.variable).chain(made).collect();
    check(&scope, &generated, &in_force)?;

    let InForce { config, .. } = in_force;
    let mut warnings = Vec::new();
    let rotated = async {
        let config_of_resources = config.clone();
        let rotation = resources::rotate(
            &root,
            config_of_resources,
            &environment,
            &scope,
            &mut warnings,
        );
        let rotation = rotation.await?;
        // A file can hold a value of any namespace.
        let written = env_files::write(&root, &config, &environment).await;
        let written = written.map_err(|error| Error::RotatedOnly(Box::new(error)))?;
        Ok::<_, Error>((rotation, written))
    };
    let (rotation, EnvFiles { files, left_out }) = match rotated.await {
        Ok(rotated) => rotated,
        Err(error) => return Err(error.after(warnings)),
    };
    warnings.extend(left_out.iter().map(Warning::from));
    warnings.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Rotate {
        environment,
        scope,
        rotation,
        env_files: files,
        warnings,
    })
}

/// What the command line asks to rotate.
fn scope(args: args::Rotate, root: &Path, in_force: &InForce) -> Result<Scope, Error> {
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
        None => in_force.default_namespace(root)?.to_owned(),
    };
    Ok(match name {
        Some(name) => Scope::Variable { namespace, name },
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
        Scope::Variable { namespace, name } => (namespace, Some(name)),
    };
    // A variant has the same names as its namespace.
    let of_namespace: BTreeSet<_> = generated
        .iter()
        .filter(|name| name.namespace == *namespace)
        .map(|name| name.name.as_str())
        .collect();
    let declared = in_force.config.namespaces.get(namespace);
    if declared.is_none() && of_namespace.is_empty() {
        return Err(in_force.no_such_namespace(namespace));
    }
    let Some(name) = variable.filter(|name| !of_namespace.contains(name.as_str())) else {
        return Ok(());
    };

    // It names no file, because an included namespace is not in the root config.
    let mut sets = in_force.config.sets();
    let mut message =
        if sets.any(|set| set.name.namespace == *namespace && set.variables.contains_key(name)) {
            format!("the value of {namespace}.{name} is fixed in the config")
        } else {
            format!("there is no variable {namespace}.{name} in the config")
        };
    if !of_namespace.is_empty() {
        message.push_str("; in this namespace, these can be rotated: ");
        let of_namespace: Vec<_> = of_namespace.into_iter().collect();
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
            env_files,
            warnings: _,
        } = self;
        let written = env_files.iter().filter(|file| !file.is_kept());
        if rotated.is_empty() && removed.is_empty() && renewed.is_empty() {
            match scope {
                Scope::Environment => write!(f, "environment {environment}"),
                Scope::Namespace(namespace) => write!(f, "namespace {namespace}"),
                Scope::Variable { namespace, name } => write!(f, "{namespace}.{name}"),
            }?;
            f.write_str(" has no generated value to rotate")?;
            for file in written {
                write!(f, "\n{file}")?;
            }
            return Ok(());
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
        for file in written {
            writeln!(f, "{file}")?;
        }
        f.write_str("running programs keep the old values until they are started again")
    }
}
