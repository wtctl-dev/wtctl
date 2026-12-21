//! What the commands do with the resources of an environment.

use wtctl_adapters::Adapters;
use wtctl_model::Id;

use super::client::{self, EnvironmentRecords, Removal};
use super::error::Error;
use super::output::Warning;
use crate::orchestrator::{
    Declared, Leftover, NotSetUp, Reason, Removed, Report, Resources, Unremovable,
};

/// Brings the resources of the environment in line with those that the config asks for.
pub(super) async fn set_up(
    project: &Id,
    environment: &str,
    declared: Vec<Declared>,
) -> Result<Report, Error> {
    let id = Id::parse(environment)
        .ok_or_else(|| client::wrong_answer("the ID of the environment is none"))?;
    let mut report = Report::default();
    let resources = of(environment);
    let set_up = resources.set_up(project, &id, declared, &mut report);
    if let Err(error) = set_up.await {
        // A failure has no result that could say what is gone.
        let removed = report.removed.iter().map(Warning::from);
        let left_behind = report.leftovers.iter().map(Warning::from);
        return Err(Error::from(error).after(removed.chain(left_behind).collect()));
    }
    Ok(report)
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
        let because = because(*reason);
        Self {
            name: resource.to_string(),
            message: format!("the resource {resource} was removed, because {because}"),
        }
    }
}

/// Says why `attach` removed a resource.
pub(super) const fn because(reason: Reason) -> &'static str {
    match reason {
        Reason::SettingsChanged => "its settings have changed",
        Reason::NotInConfig => "the config no longer has it",
    }
}
