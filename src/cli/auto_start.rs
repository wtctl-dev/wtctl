use wtctl_platform::{AutoStartLock, Directories};

use super::error::Error;
use super::server;
use super::service::{AutoStart, Service};

pub(super) async fn turn_on() -> Result<AutoStart, Error> {
    let directories = Directories::from_env()?;
    let service = Service::new()?;
    service.reach().await.map_err(|error| match error {
        Error::AutoStartUnavailable(reason) => Error::AutoStartUnavailable(format!(
            "{reason}; run `wtctl server start` to start the server without it"
        )),
        other => other,
    })?;

    let _lock = lock(&directories).await?;
    let content = service.content(&directories)?;
    let before = Before::of(&service).await?;
    // A server that the service manager did not start would keep its own out.
    server::end().await?;

    let turned_on = async {
        if before.registration.is_some() {
            service.unregister().await?;
        }
        server::prepare_log(&directories)?;
        service.register(&content.text).await?;
        service.start().await?;
        server::answers_soon(&directories).await
    };
    match turned_on.await {
        Ok(()) => Ok(AutoStart::ON),
        Err(error) => Err(before.restore(&service, &directories, &error).await),
    }
}

pub(super) async fn turn_off() -> Result<AutoStart, Error> {
    if Service::registered().is_none() {
        return Ok(AutoStart::OFF);
    }
    let directories = Directories::from_env()?;
    let _lock = lock(&directories).await?;
    // Another command may have turned it off in the meantime.
    let Some(service) = Service::registered() else {
        return Ok(AutoStart::OFF);
    };
    service.reach().await?;
    let before = Before::of(&service).await?;

    let turned_off = async {
        service.unregister().await?;
        // Only a server that ran under the service manager is gone now.
        if before.is_missing().await {
            server::start_detached(&directories).await?;
        }
        Ok(())
    };
    match turned_off.await {
        Ok(()) => Ok(AutoStart::OFF),
        Err(error) => Err(before.restore(&service, &directories, &error).await),
    }
}

/// Waits until no other command turns auto-start on or off. Two at once could
/// each undo what the other has done.
async fn lock(directories: &Directories) -> Result<AutoStartLock, Error> {
    let directories = directories.clone();
    tokio::task::spawn_blocking(move || AutoStartLock::acquire(&directories))
        .await
        .map_err(|e| Error::AutoStartFailed(e.to_string()))?
        .map_err(|e| Error::AutoStartFailed(e.to_string()))
}

/// What a command that fails has to leave behind.
struct Before {
    registration: Option<String>,
    running: bool,
}

impl Before {
    async fn of(service: &Service) -> Result<Self, Error> {
        Ok(Self {
            registration: service.text()?,
            running: server::status().await?.running,
        })
    }

    /// Puts everything back, and returns the error to report.
    async fn restore(&self, service: &Service, directories: &Directories, error: &Error) -> Error {
        service.discard().await;

        let mut restored = self.restore_registration(service, directories).await;
        if self.is_missing().await {
            // Better a server that does not come back after a crash than none.
            restored = restored.and(server::start_detached(directories).await);
        }
        Error::AutoStartFailed(match restored {
            Ok(()) => error.to_string(),
            Err(second) => {
                format!("{error}; what was there before could not be restored: {second}")
            }
        })
    }

    async fn restore_registration(
        &self,
        service: &Service,
        directories: &Directories,
    ) -> Result<(), Error> {
        let Some(text) = &self.registration else {
            return Ok(());
        };
        service.register(text).await?;
        if self.is_missing().await {
            service.start().await?;
            server::answers_soon(directories).await?;
        }
        Ok(())
    }

    /// Whether a server was running, and none is now.
    async fn is_missing(&self) -> bool {
        self.running && matches!(server::status().await, Ok(status) if !status.running)
    }
}
