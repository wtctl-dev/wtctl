use std::fmt;
use std::fs;
use std::io;

use serde::Serialize;
use wtctl_platform::{AutoStartLock, Content, Directories, Harmless, Invocation, Registration};

use super::error::Error;

/// Waits until no other command turns auto-start on or off, or starts a server.
/// Two at once could each undo what the other has done.
pub(super) async fn lock() -> Result<AutoStartLock, Error> {
    let directories = Directories::from_home()?;
    tokio::task::spawn_blocking(move || AutoStartLock::acquire(&directories))
        .await
        .map_err(|e| Error::AutoStartFailed(e.to_string()))?
        .map_err(|e| Error::AutoStartFailed(e.to_string()))
}

/// The server as the service manager of the system knows it.
pub(super) struct Service(Registration);

impl Service {
    /// The service while auto-start is on. Only the file says so, so this works
    /// without a service manager.
    pub(super) fn registered() -> Option<Self> {
        Registration::from_env()
            .filter(|registration| registration.file.exists())
            .map(Self)
    }

    /// The service, whether or not it is registered yet.
    pub(super) fn new() -> Result<Self, Error> {
        Registration::from_env().map(Self).ok_or_else(|| {
            Error::AutoStartFailed(
                "there is nowhere to register the server: set HOME to an absolute path".to_owned(),
            )
        })
    }

    /// Fails when the service manager cannot be reached, and changes nothing.
    pub(super) async fn reach(&self) -> Result<(), Error> {
        run(&self.0.check)
            .await
            .map_err(Error::AutoStartUnavailable)
    }

    /// What the registration file has to hold for the program that runs now.
    pub(super) fn content(&self, directories: &Directories) -> Result<Content, Error> {
        let program = std::env::current_exe().map_err(|e| {
            Error::AutoStartFailed(format!("cannot find the program of wtctl: {e}"))
        })?;
        self.0
            .content(&program, directories)
            .map_err(|e| Error::AutoStartFailed(e.to_string()))
    }

    /// What the registration file holds, if there is one.
    pub(super) fn text(&self) -> Result<Option<String>, Error> {
        let file = &self.0.file;
        match fs::read(file) {
            Ok(text) => Ok(Some(String::from_utf8_lossy(&text).into_owned())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::AutoStartFailed(format!(
                "cannot read {}: {error}",
                file.display()
            ))),
        }
    }

    /// The directories of the registered server. They can be others than those of
    /// this shell, which are `own`.
    pub(super) fn directories(&self, own: &Directories) -> Result<Directories, Error> {
        let registered = self.text()?.and_then(|text| self.0.directories(&text));
        Ok(registered.unwrap_or_else(|| own.clone()))
    }

    /// Fails when the service manager would start another program than this
    /// one, or a server that this program could not find.
    pub(super) fn check_fit(&self, directories: &Directories) -> Result<(), Error> {
        let text = self.text()?.unwrap_or_default();
        if self.content(directories)?.fits(&text) {
            return Ok(());
        }
        Err(Error::AutoStartFailed(format!(
            "{} is for another wtctl program or other directories than this command uses; \
             run `wtctl server auto-start on` to replace it",
            self.0.file.display()
        )))
    }

    /// Writes the registration file, and makes it known to the service manager.
    pub(super) async fn register(&self, text: &str) -> Result<(), Error> {
        let file = &self.0.file;
        file.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(file, text))
            .map_err(|e| Error::AutoStartFailed(format!("cannot write {}: {e}", file.display())))?;
        run_all(&self.0.enable).await
    }

    pub(super) async fn start(&self) -> Result<(), Error> {
        run_all(&self.0.start).await
    }

    /// Stops the server, and any start of it that is still to come.
    pub(super) async fn stop(&self) -> Result<(), Error> {
        run_all(&self.0.stop).await
    }

    /// Has the service manager stop the server and forget it.
    pub(super) async fn unregister(&self) -> Result<(), Error> {
        run_all(&self.0.disable).await?;
        self.remove_file()?;
        run_all(&self.0.forget).await
    }

    /// Leaves nothing registered after a failure, as far as that can be done.
    pub(super) async fn discard(&self) {
        let _ = run_all(&self.0.disable).await;
        let _ = self.remove_file();
        let _ = run_all(&self.0.forget).await;
    }

    fn remove_file(&self) -> Result<(), Error> {
        let file = &self.0.file;
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::AutoStartFailed(
                format!("cannot remove {}: {error}", file.display()),
            )),
            _ => Ok(()),
        }
    }
}

#[derive(Serialize)]
pub(super) struct AutoStart {
    auto_start: bool,
}

impl AutoStart {
    pub(super) const ON: Self = Self { auto_start: true };
    pub(super) const OFF: Self = Self { auto_start: false };

    pub(super) fn current() -> Self {
        Self {
            auto_start: Service::registered().is_some(),
        }
    }
}

impl fmt::Display for AutoStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.auto_start {
            "auto-start is on"
        } else {
            "auto-start is off"
        })
    }
}

async fn run_all(invocations: &[Invocation]) -> Result<(), Error> {
    for invocation in invocations {
        run(invocation).await.map_err(Error::AutoStartFailed)?;
    }
    Ok(())
}

/// Runs a program of the service manager. A failure is told in that program's
/// own words.
async fn run(invocation: &Invocation) -> Result<(), String> {
    let program = invocation.program;
    let ended = wtctl_exec::run(program, &invocation.args)
        .await
        .map_err(|e| format!("cannot run `{program}`: {e}"))?;

    let harmless = match invocation.harmless {
        Harmless::None => false,
        Harmless::Status(status) => ended.status.code() == Some(status),
        Harmless::All => true,
    };
    if ended.status.success() || harmless {
        return Ok(());
    }
    let words: Vec<_> = ended.error.split_whitespace().collect();
    Err(if words.is_empty() {
        format!("`{program}` failed with {}", ended.status)
    } else {
        format!("`{program}` said: {}", words.join(" "))
    })
}
