//! Keeps two commands from starting, stopping or removing the resources of one environment at the
//! same time. Docker Compose would leave some of them running and others not.

use std::fmt::Display;

use tokio::task::spawn_blocking;
use wtctl_model::Id;
use wtctl_platform::{Directories, EnvironmentLock};

use super::client;
use super::error::Error;
use super::output;

/// Waits until no other command has the lock, and says so when it has to. The environment can be
/// gone by then.
pub(super) async fn take(environment: &str) -> Result<EnvironmentLock, Error> {
    let id = Id::parse(environment)
        .ok_or_else(|| client::wrong_answer("the ID of the environment is none"))?;
    let failed = |reason: &dyn Display| {
        Error::ResourceFailed(format!(
            "the resources of environment {environment} cannot be locked: {reason}"
        ))
    };
    let directories = Directories::from_env()?;
    let is_free = EnvironmentLock::try_acquire(&directories, &id);
    if let Some(lock) = is_free.map_err(|error| failed(&error))? {
        return Ok(lock);
    }
    output::progress(&format!(
        "waiting for another command that starts, stops or removes the resources of environment \
         {environment}"
    ));
    let taken = spawn_blocking(move || EnvironmentLock::acquire(&directories, &id));
    let taken = taken.await.map_err(|error| failed(&error))?;
    taken.map_err(|error| failed(&error))
}
