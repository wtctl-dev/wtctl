use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::Duration;

use serde::Serialize;
use tokio::time::{Instant, sleep, timeout};
use wtctl_exec::Streams;
use wtctl_platform::{AutoStartLock, Directories};

use super::client;
use super::error::Error;
use super::newer_version::NewerVersion;
use super::service::{self, AutoStart, Service};
use crate::protocol::{Database, Request};

/// How long a server that was started may take to answer.
const START_LIMIT: Duration = Duration::from_secs(10);
const START_PAUSE: Duration = Duration::from_millis(50);

/// How long another server may take to answer after the one that was started has
/// exited. When two start commands meet, the server of one exits because the
/// other's holds the lock, which may not listen yet.
const OTHER_SERVER_LIMIT: Duration = Duration::from_secs(1);

#[derive(Serialize)]
pub(super) struct Status {
    running: bool,
    socket: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(flatten)]
    database: Option<DatabaseStatus>,
    #[serde(flatten)]
    auto_start: AutoStart,
    newer_version: Option<NewerVersion>,
}

#[derive(Serialize)]
struct DatabaseStatus {
    #[serde(rename = "database")]
    path: String,
    #[serde(rename = "database_layout")]
    layout: usize,
}

pub(super) async fn status() -> Result<Status, Error> {
    let directories = Directories::from_env()?;
    let socket = directories.socket();
    let (version, database) = match client::send(&socket, Request::Status).await {
        Ok(server) => (Some(server.version), server.database),
        // Its refusal says all there is to report about a server of another
        // version.
        Err(Error::VersionMismatch { server }) => (Some(server), None),
        Err(Error::ServerNotRunning { .. }) => (None, None),
        Err(error) => return Err(error),
    };
    Ok(Status {
        running: version.is_some(),
        socket: socket.display().to_string(),
        version,
        database: database.map(|Database { path, layout }| DatabaseStatus { path, layout }),
        auto_start: AutoStart::current(),
        newer_version: NewerVersion::find(&directories),
    })
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.version {
            Some(version) => write!(f, "server {version} is running at {}", self.socket)?,
            None => write!(f, "no server is running at {}", self.socket)?,
        }
        if let Some(DatabaseStatus { path, layout }) = &self.database {
            write!(f, "\nits database is {path}, with layout version {layout}")?;
        }
        write!(f, "\n{}", self.auto_start)?;
        match &self.newer_version {
            Some(newer) => write!(f, "\n\n{newer}"),
            None => Ok(()),
        }
    }
}

#[derive(Serialize)]
pub(super) struct Stop {
    stopped: bool,
}

pub(super) async fn stop() -> Result<Stop, Error> {
    let directories = Directories::from_env()?;
    let stop = end().await?;
    // After a failure, the service manager may be about to start the server
    // again. If it cannot be reached, there is nothing here to stop.
    if !stop.stopped
        && let Some(service) = Service::registered()
        // Otherwise it is not the server that this shell means.
        && service.directories(&directories)?.socket() == directories.socket()
        && service.reach().await.is_ok()
    {
        service.stop().await?;
    }
    Ok(stop)
}

/// Whether a server with these directories is running, of whatever version.
pub(super) async fn is_running(directories: &Directories) -> Result<bool, Error> {
    match client::send(&directories.socket(), Request::Status).await {
        Ok(_) | Err(Error::VersionMismatch { .. }) => Ok(true),
        Err(Error::ServerNotRunning { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Stops the server that answers, if there is one.
pub(super) async fn end() -> Result<Stop, Error> {
    let socket = Directories::from_env()?.socket();
    match client::send(&socket, Request::Stop).await {
        Ok(server) => {
            server.exited(&socket).await?;
            Ok(Stop { stopped: true })
        }
        Err(Error::ServerNotRunning { .. }) => Ok(Stop { stopped: false }),
        Err(error) => Err(error),
    }
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.stopped {
            "the server has stopped"
        } else {
            "no server was running"
        })
    }
}

#[derive(Serialize)]
pub(super) struct Start {
    started: bool,
}

pub(super) async fn start() -> Result<Start, Error> {
    let program = own_program(Error::ServerStartFailed)?;
    let _lock = lock().await;
    start_locked(&program).await
}

/// The path of this program. A command has to ask before it waits for anything: when wtctl is
/// upgraded meanwhile, Linux no longer gives a path that can be started. `failed` makes the error
/// of that command.
pub(super) fn own_program(failed: fn(String) -> Error) -> Result<PathBuf, Error> {
    std::env::current_exe().map_err(|e| failed(format!("cannot find the program of wtctl: {e}")))
}

/// Keeps auto-start as it is while a server is started. Otherwise that server
/// could take the place of one that is about to run under the service manager.
async fn lock() -> Option<AutoStartLock> {
    // A user for whom there can be no such lock can still have a server.
    service::lock().await.ok()
}

async fn start_locked(program: &Path) -> Result<Start, Error> {
    let directories = Directories::from_env()?;
    let service = Service::registered();
    if let Some(service) = &service {
        service.reach().await?;
    }

    let socket = directories.socket();
    match client::send(&socket, Request::Status).await {
        Ok(server) if server.stopping => server.exited(&socket).await?,
        Ok(_) => return Ok(Start { started: false }),
        Err(Error::ServerNotRunning { .. }) => {}
        Err(error) => return Err(error),
    }

    if let Some(service) = service {
        service.check_fit(program, &directories)?;
        prepare_log(&directories)?;
        service.start().await?;
        answers_soon(&directories).await?;
    } else {
        start_detached(program, &directories).await?;
    }
    Ok(Start { started: true })
}

/// Starts `program` as a server apart from the service manager, and waits for its answer.
pub(super) async fn start_detached(program: &Path, directories: &Directories) -> Result<(), Error> {
    let mut server = spawn(program, directories)?;
    let (socket, log) = (directories.socket(), directories.log());
    comes_up(Some(&mut server), &socket, &log, START_LIMIT).await
}

/// Gets the log ready for a server that the service manager starts. It opens
/// the log itself, but neither keeps it private nor moves a large one aside.
pub(super) fn prepare_log(directories: &Directories) -> Result<(), Error> {
    open_log(directories).map(drop)
}

fn open_log(directories: &Directories) -> Result<File, Error> {
    wtctl_platform::open_log(directories).map_err(|e| Error::ServerStartFailed(e.to_string()))
}

/// Waits for the server that the service manager was asked to start.
pub(super) async fn answers_soon(directories: &Directories) -> Result<(), Error> {
    comes_up(None, &directories.socket(), &directories.log(), START_LIMIT).await
}

/// Runs `program`, which is a wtctl, as a foreground server, apart from the terminal.
fn spawn(program: &Path, directories: &Directories) -> Result<Child, Error> {
    let log = open_log(directories)?;
    let streams = Streams {
        input: Stdio::null(),
        output: Stdio::null(),
        error: log.into(),
    };
    // In any other directory, the server could keep a worktree in use.
    wtctl_exec::start_detached(
        program,
        &[OsStr::new("server")],
        &directories.variables(),
        directories.state(),
        streams,
    )
    .map_err(|e| Error::ServerStartFailed(format!("cannot run {}: {e}", program.display())))
}

/// Waits until a server answers on `socket`. If none does, `server` is not left
/// running. Without a `server`, what was started belongs to the service manager.
async fn comes_up(
    mut server: Option<&mut Child>,
    socket: &Path,
    log: &Path,
    limit: Duration,
) -> Result<(), Error> {
    // The server's own reason is in its log, and nowhere else.
    let failed =
        |what: &str| Error::ServerStartFailed(format!("{what}; its log is {}", log.display()));

    match timeout(limit, answers(server.as_deref_mut(), socket)).await {
        Ok(Ok(true)) => Ok(()),
        Ok(Ok(false)) => Err(failed("it exited before it answered")),
        Ok(Err(error)) => Err(error),
        Err(_) => {
            let ended = if let Some(server) = server {
                // It fails only when the server has exited by itself.
                let _ = server.kill();
                "it was ended because "
            } else {
                ""
            };
            Err(failed(&format!(
                "{ended}it had not answered after {} seconds",
                limit.as_secs()
            )))
        }
    }
}

/// Waits until a server answers, or until `server` has exited and no other has
/// taken its place.
async fn answers(mut server: Option<&mut Child>, socket: &Path) -> Result<bool, Error> {
    let mut exited_at = None;
    loop {
        if exited_at.is_none()
            && let Some(server) = &mut server
            && matches!(server.try_wait(), Ok(Some(_)))
        {
            exited_at = Some(Instant::now());
        }
        sleep(START_PAUSE).await;
        match client::send(socket, Request::Status).await {
            Ok(server) if !server.stopping => return Ok(true),
            Err(error @ Error::VersionMismatch { .. }) => return Err(error),
            _ if exited_at.is_some_and(|at| at.elapsed() > OTHER_SERVER_LIMIT) => return Ok(false),
            _ => {}
        }
    }
}

impl fmt::Display for Start {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.started {
            "the server has started"
        } else {
            "a server is already running"
        })
    }
}

#[derive(Serialize)]
pub(super) struct Restart {
    #[serde(flatten)]
    stop: Stop,
    #[serde(flatten)]
    start: Start,
}

pub(super) async fn restart() -> Result<Restart, Error> {
    let program = own_program(Error::ServerStartFailed)?;
    let _lock = lock().await;
    // While there is still a server to keep.
    if let Some(service) = Service::registered() {
        service.reach().await?;
        service.check_fit(&program, &Directories::from_env()?)?;
    }
    Ok(Restart {
        stop: end().await?,
        start: start_locked(&program).await?,
    })
}

impl fmt::Display for Restart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\n{}", self.stop, self.start)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    #[tokio::test]
    async fn a_server_that_never_answers_is_not_left_running() {
        let streams = Streams {
            input: Stdio::piped(),
            output: Stdio::null(),
            error: Stdio::null(),
        };
        // It runs until its input is closed, and never listens.
        let mut server =
            wtctl_exec::start_detached(Path::new("cat"), &[], &[], Path::new("/"), streams)
                .unwrap();

        let nowhere = Path::new("/nonexistent/server.sock");
        let limit = Duration::from_millis(200);
        let result = comes_up(Some(&mut server), nowhere, Path::new("/log"), limit).await;

        assert!(matches!(result, Err(Error::ServerStartFailed(_))));
        assert_eq!(server.wait().unwrap().signal(), Some(9));
    }
}
