use std::path::PathBuf;

use wtctl_platform::Directories;

use super::error::Error;
use super::server;
use super::service::{self, AutoStart, Service};

pub(super) async fn turn_on() -> Result<AutoStart, Error> {
    let program = server::own_program(Error::AutoStartFailed)?;
    let directories = Directories::from_env()?;
    let service = Service::new()?;
    service.reach().await.map_err(|error| match error {
        Error::AutoStartUnavailable(reason) => Error::AutoStartUnavailable(format!(
            "{reason}; run `wtctl server start` to start the server without it"
        )),
        other => other,
    })?;

    let _lock = service::lock().await?;
    let content = service.content(&program, &directories)?;
    let before = Before::of(program, &service, &directories).await?;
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
    let program = server::own_program(Error::AutoStartFailed)?;
    let directories = Directories::from_env()?;
    let _lock = service::lock().await?;
    // Another command may have turned it off in the meantime.
    let Some(service) = Service::registered() else {
        return Ok(AutoStart::OFF);
    };
    service.reach().await?;
    let before = Before::of(program, &service, &directories).await?;

    let turned_off = async {
        service.unregister().await?;
        // Only a server that ran under the service manager is gone now.
        before.start_missing().await
    };
    match turned_off.await {
        Ok(()) => Ok(AutoStart::OFF),
        Err(error) => Err(before.restore(&service, &directories, &error).await),
    }
}

/// What a command that fails has to leave behind.
struct Before {
    /// The wtctl that starts a server again.
    program: PathBuf,
    registration: Option<String>,
    /// The directories of every server that was running. The registered one can
    /// have others than this shell.
    running: Vec<Directories>,
}

impl Before {
    async fn of(program: PathBuf, service: &Service, own: &Directories) -> Result<Self, Error> {
        let registered = service.directories(own)?;
        let shares_socket = registered.socket() == own.socket();
        let mut running = Vec::new();
        if server::is_running(&registered).await? {
            running.push(registered);
        }
        if !shares_socket && server::is_running(own).await? {
            running.push(own.clone());
        }
        Ok(Self {
            program,
            registration: service.text()?,
            running,
        })
    }

    /// Puts everything back, and returns the error to report.
    async fn restore(&self, service: &Service, own: &Directories, error: &Error) -> Error {
        service.discard().await;

        let restored = self.restore_registration(service, own).await;
        // Better a server that does not come back after a crash than none.
        let restored = restored.and(self.start_missing().await);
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
        own: &Directories,
    ) -> Result<(), Error> {
        let Some(text) = &self.registration else {
            return Ok(());
        };
        service.register(text).await?;
        let registered = service.directories(own)?;
        for directories in &self.running {
            if directories.socket() == registered.socket() && is_missing(directories).await {
                service.start().await?;
                runs(server::answers_soon(directories).await)?;
            }
        }
        Ok(())
    }

    /// Starts every server that was running and is not any more.
    async fn start_missing(&self) -> Result<(), Error> {
        let mut started = Ok(());
        for directories in &self.running {
            if is_missing(directories).await {
                let server = server::start_detached(&self.program, directories).await;
                started = started.and(runs(server));
            }
        }
        started
    }
}

/// Accepts a server of another version, which is what starts when wtctl was upgraded while this
/// command waited. Every later command is of that version too.
fn runs(started: Result<(), Error>) -> Result<(), Error> {
    match started {
        Err(Error::VersionMismatch { .. }) => Ok(()),
        other => other,
    }
}

async fn is_missing(directories: &Directories) -> bool {
    matches!(server::is_running(directories).await, Ok(false))
}
