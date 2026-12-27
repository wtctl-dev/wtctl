//! What the commands do with the resources of an environment.

use std::collections::BTreeMap;
use std::path::Path;

use wtctl_adapters::{Adapters, Failure};
use wtctl_config::Config;
use wtctl_model::{GeneratedValue, Id, Outputs, ResourceName, Rotation, Scope, VaultScope};

use super::client::{self, EnvironmentRecords, Removal};
use super::error::Error;
use super::output::Warning;
use crate::orchestrator::{
    self, Folders, Leftover, NoVaultValue, NotRotated, NotSetUp, Prepared, Reason, Removed, Report,
    Resources, SettingsError, Sources, Unremovable,
};

/// Fails when a resource needs a value that the shell does not have, or one of `gaps`,
/// which the vault does not give. Nothing is asked of the server.
pub(super) fn require_values(config: &Config, gaps: &[NoVaultValue]) -> Result<(), Error> {
    let missing = orchestrator::missing_for_resources(config, gaps, |name| std::env::var_os(name));
    if missing.is_empty() {
        Ok(())
    } else {
        Err(Error::ValueMissing(missing))
    }
}

/// Fills in the resources of the config, and finds out what there is to do for them.
/// `generated` are the values of the variables.
pub(super) async fn prepare(
    root: &Path,
    config: &Config,
    environment: &str,
    generated: Vec<GeneratedValue>,
) -> Result<Prepared, Error> {
    let resources = of(environment);
    let needed = orchestrator::needed_from_vault_by_resources(config);
    let vault = if needed.is_empty() {
        Vec::new()
    } else {
        let scope = VaultScope::Environment {
            id: environment.to_owned(),
            project: config.project.to_string(),
        };
        client::vault_values(scope, needed).await?
    };
    let sources = Sources {
        environment,
        generated,
        vault,
        outputs: BTreeMap::new(),
        shell: |name: &str| std::env::var_os(name),
    };
    let declared = orchestrator::declared(config, &resources.adapters, &sources)?;
    let folders = Folders::new(root, config);
    Ok(resources.prepare(declared, folders).await?)
}

/// Brings the resources of the environment in line with those that the config asks for.
pub(super) async fn set_up(
    project: &Id,
    environment: &str,
    prepared: Prepared,
) -> Result<Report, Error> {
    let id = Id::parse(environment)
        .ok_or_else(|| client::wrong_answer("the ID of the environment is none"))?;
    let mut report = Report::default();
    let resources = of(environment);
    let set_up = resources.set_up(project, &id, prepared, &mut report);
    if let Err(error) = set_up.await {
        // A failure has no result that could say what is gone.
        let removed = report.removed.iter().map(Warning::from);
        let left_behind = report.leftovers.iter().map(Warning::from);
        return Err(Error::from(error).after(removed.chain(left_behind).collect()));
    }
    Ok(report)
}

/// Replaces the generated values in the scope, and gives them to the resources that need
/// them.
pub(super) async fn rotate(
    root: &Path,
    config: Config,
    environment: &str,
    scope: &Scope,
) -> Result<Rotation, Error> {
    let mut leftovers = Vec::new();
    let resources = of(environment);
    let shell = |name: &str| std::env::var_os(name);
    let rotated = resources.rotate(config, scope, environment, root, shell, &mut leftovers);
    let rotated = rotated.await;
    rotated.map_err(|error| Error::from(error).after(leftovers.iter().map(Warning::from).collect()))
}

/// What each resource gives that the environment has.
pub(super) async fn outputs(
    environment: &str,
) -> Result<BTreeMap<ResourceName, Result<Outputs, Failure>>, Error> {
    of(environment).outputs().await
}

/// Removes the resources of the environment, and then the environment. A warning is added
/// for each thing that is left behind, also when this fails.
pub(super) async fn take_down(
    environment: &str,
    warnings: &mut Vec<Warning>,
) -> Result<Removal, Error> {
    let mut leftovers = Vec::new();
    let taken_down = of(environment).take_down(&mut leftovers).await;
    warnings.extend(leftovers.iter().map(Warning::from));
    taken_down
}

fn of(environment: &str) -> Resources<EnvironmentRecords> {
    Resources {
        adapters: Adapters::built_in(),
        records: EnvironmentRecords {
            environment: environment.to_owned(),
        },
    }
}

impl From<NotSetUp<Self>> for Error {
    fn from(error: NotSetUp<Self>) -> Self {
        match error {
            NotSetUp::Records(error) => error,
            NotSetUp::NotCreated { resource, reason } => Self::ResourceFailed(format!(
                "the resource {resource} cannot be created: {reason}"
            )),
            NotSetUp::NotStarted { resource, reason } => Self::ResourceFailed(format!(
                "the resource {resource} cannot be started: {reason}; run `wtctl attach` to \
                 try again, or `wtctl detach` before it to start afresh, without any data of this \
                 environment"
            )),
            NotSetUp::NotRenewed { resource, reason } => Self::ResourceFailed(format!(
                "the resource {resource} may not have its new values yet: {reason}; run \
                 `wtctl attach` to finish it"
            )),
            NotSetUp::NotRemoved(Unremovable {
                resource,
                description,
                reason,
            }) => Self::ResourceFailed(format!(
                "the resource {resource}, {description}, cannot be removed: {reason}"
            )),
            NotSetUp::EnvironmentGone => Self::EnvironmentGone,
        }
    }
}

impl From<NotRotated<Self>> for Error {
    fn from(error: NotRotated<Self>) -> Self {
        match error {
            NotRotated::ValueMissing(missing) => Self::ValueMissing(missing),
            NotRotated::AttachFirst { resource, reason } => Self::ResourceFailed(format!(
                "nothing was replaced, because the resource {resource} cannot be given a new \
                 value: {reason}; run `wtctl attach` first, which creates a resource from \
                 scratch when its settings have changed, and removes it with its data when the \
                 config no longer has it"
            )),
            NotRotated::Settings(error) => error.into(),
            NotRotated::Resources(error) => error.into(),
        }
    }
}

impl From<SettingsError> for Error {
    fn from(error: SettingsError) -> Self {
        match error {
            SettingsError::NoValue(_) => client::wrong_answer(&error.to_string()),
            // It was there a moment ago.
            SettingsError::Missing(missing) => Self::ValueMissing(vec![missing]),
            SettingsError::TooLong { .. } | SettingsError::NoAdapter { .. } => {
                Self::ResourceFailed(error.to_string())
            }
        }
    }
}

impl From<&Leftover> for Warning {
    fn from(leftover: &Leftover) -> Self {
        Self {
            name: leftover.resource().to_string(),
            message: leftover.to_string(),
        }
    }
}

impl From<&Removed> for Warning {
    fn from(Removed { resource, reason }: &Removed) -> Self {
        let because = match reason {
            Reason::SettingsChanged => "its settings have changed",
            Reason::NotInConfig => "the config no longer has it",
        };
        Self {
            name: resource.to_string(),
            message: format!("the resource {resource} was removed, because {because}"),
        }
    }
}
