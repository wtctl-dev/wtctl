//! What the commands do with the resources of an environment.

use std::collections::BTreeMap;
use std::path::Path;

use wtctl_adapters::{Adapters, Failure};
use wtctl_config::Config;
use wtctl_model::{GeneratedValue, Id, Outputs, ResourceName, Rotation, Scope, VaultScope};
use wtctl_platform::EnvironmentLock;

use super::client::{self, EnvironmentRecords, Removal};
use super::error::Error;
use super::output::{self, Warning};
use crate::orchestrator::{
    self, Folders, Leftover, NoVaultValue, NotRotated, NotSetUp, NotStopped, NotSuspended,
    Prepared, Reason, Records, Removed, Report, Resources, Resumed, RotationReport, SettingsError,
    Sources, Suspended, Unremovable,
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

/// Waits until no other command changes the resources of the environment, or the values that they
/// use, and keeps every other one from doing so.
pub(super) async fn lock(environment: &str) -> Result<EnvironmentLock, Error> {
    of(environment).records.lock().await
}

/// Fills in the resources of the config, and finds out what there is to do for them.
/// `generated` are the values of the variables, which were read while the `lock` was held. A
/// suspended environment may have to be started for this, and there is a warning when that fails.
pub(super) async fn prepare(
    lock: EnvironmentLock,
    root: &Path,
    config: &Config,
    environment: &str,
    generated: Vec<GeneratedValue>,
) -> Result<(Prepared<EnvironmentLock>, Option<Warning>), Error> {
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
    let mut not_resumed = None;
    let prepared = resources.prepare(lock, declared, folders, &mut not_resumed);
    let prepared = prepared.await;
    let warning = not_resumed.map(|error| not_started_first(&error.into()));
    match prepared {
        Ok(prepared) => Ok((prepared, warning)),
        Err(error) => Err(Error::from(error).after(warning.into_iter().collect())),
    }
}

/// The warning that a suspended environment could not be started before something that can need
/// it.
pub(super) fn not_started_first(reason: &Error) -> Warning {
    Warning {
        name: "environment".to_owned(),
        message: format!(
            "the environment is suspended, and not everything in it could be started first: \
             {reason}"
        ),
    }
}

/// Brings the resources of the environment in line with those that the config asks for.
pub(super) async fn set_up(
    project: &Id,
    environment: &str,
    prepared: Prepared<EnvironmentLock>,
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

/// Stops the resources of the environment that can stop.
pub(super) async fn suspend(environment: &str) -> Result<Suspended, Error> {
    Ok(of(environment).suspend().await?)
}

/// Starts the resources of the environment again when it is suspended, and says so. It returns
/// the warnings about those that stay as they are. There is nothing when it was not suspended.
pub(super) async fn resume(
    root: &Path,
    config: &Config,
    environment: &str,
) -> Result<Option<Vec<Warning>>, Error> {
    // Without this look, every command would wait for the one that has the lock.
    if client::suspension(environment.to_owned()).await?.is_none() {
        return Ok(None);
    }
    output::progress(&format!(
        "environment {environment} is suspended; starting it again"
    ));
    let resumed = of(environment).resume(&Folders::new(root, config)).await?;
    // Another command can have started it meanwhile.
    Ok(Some(resumed.as_ref().map_or_default(not_resumed)))
}

fn not_resumed(resumed: &Resumed) -> Vec<Warning> {
    let unfinished = resumed.unfinished.iter();
    let warnings = unfinished.map(|resource| Warning {
        name: resource.to_string(),
        message: format!(
            "the resource {resource} was not started, because it is unfinished; run `wtctl \
             attach` to finish it"
        ),
    });
    warnings.collect()
}

/// Replaces the generated values in the scope, and gives them to the resources that need
/// them. When the environment is suspended, all of them are started first, and a warning is added
/// for each one that stays as it is.
pub(super) async fn rotate(
    root: &Path,
    config: Config,
    environment: &str,
    scope: &Scope,
    warnings: &mut Vec<Warning>,
) -> Result<Rotation, Error> {
    let mut report = RotationReport::default();
    let resources = of(environment);
    let shell = |name: &str| std::env::var_os(name);
    let rotated = resources.rotate(config, scope, environment, root, shell, &mut report);
    let rotated = rotated.await;
    let RotationReport { resumed, leftovers } = report;
    if let Some(mut resumed) = resumed {
        if let Ok(rotation) = &rotated {
            // A resource that was given its new values is finished by that.
            let renewed = &rotation.renewed;
            resumed.unfinished.retain(|name| !renewed.contains(name));
        }
        warnings.extend(not_resumed(&resumed));
    }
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

impl From<NotSuspended<Self>> for Error {
    fn from(error: NotSuspended<Self>) -> Self {
        match error {
            NotSuspended::Records(error) => error,
            NotSuspended::NotStopped(failures) => {
                let failures = failures.iter().map(|NotStopped { resource, reason }| {
                    format!("the resource {resource} cannot be stopped: {reason}")
                });
                let failures: Vec<_> = failures.collect();
                Self::ResourceFailed(format!(
                    "{}; everything else has stopped; run `wtctl suspend` to try again",
                    failures.join("; ")
                ))
            }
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
