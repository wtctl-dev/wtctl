use std::ffi::OsStr;
use std::fmt;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::Duration;

use serde::Serialize;
use tokio::time::{Instant, sleep, timeout};
use wtctl_exec::Streams;
use wtctl_platform::Directories;

use super::client;
use super::error::Error;
use crate::protocol::Request;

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
}

pub(super) async fn status() -> Result<Status, Error> {
    let socket = Directories::from_env()?.socket();
    let version = match client::send(&socket, Request::Status).await {
        Ok(server) => Some(server.version),
        // Its refusal says all there is to report about a server of another
        // version.
        Err(Error::VersionMismatch { server }) => Some(server),
        Err(Error::ServerNotRunning { .. }) => None,
        Err(error) => return Err(error),
    };
    Ok(Status {
        running: version.is_some(),
        socket: socket.display().to_string(),
        version,
    })
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.version {
            Some(version) => write!(f, "server {version} is running at {}", self.socket),
            None => write!(f, "no server is running at {}", self.socket),
        }
    }
}

#[derive(Serialize)]
pub(super) struct Stop {
    stopped: bool,
}

pub(super) async fn stop() -> Result<Stop, Error> {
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
    let directories = Directories::from_env()?;
    let socket = directories.socket();
    match client::send(&socket, Request::Status).await {
        Ok(server) if server.stopping => server.exited(&socket).await?,
        Ok(_) => return Ok(Start { started: false }),
        Err(Error::ServerNotRunning { .. }) => {}
        Err(error) => return Err(error),
    }

    let mut server = spawn(&directories)?;
    comes_up(&mut server, &socket, &directories.log(), START_LIMIT).await?;
    Ok(Start { started: true })
}

/// Runs this same program as a foreground server, apart from the terminal.
fn spawn(directories: &Directories) -> Result<Child, Error> {
    let failed = |reason: String| Error::ServerStartFailed(reason);

    let log = wtctl_platform::open_log(directories).map_err(|e| failed(e.to_string()))?;
    let program = std::env::current_exe()
        .map_err(|e| failed(format!("cannot find the program of wtctl: {e}")))?;
    let streams = Streams {
        input: Stdio::null(),
        output: Stdio::null(),
        error: log.into(),
    };
    // In any other directory, the server could keep a worktree in use.
    wtctl_exec::start_detached(
        &program,
        &[OsStr::new("server")],
        directories.state(),
        streams,
    )
    .map_err(|e| failed(format!("cannot run {}: {e}", program.display())))
}

/// Waits until a server answers on `socket`. If none does, `server` is not left
/// running.
async fn comes_up(
    server: &mut Child,
    socket: &Path,
    log: &Path,
    limit: Duration,
) -> Result<(), Error> {
    // The server's own reason is in its log, and nowhere else.
    let failed =
        |what: &str| Error::ServerStartFailed(format!("{what}; its log is {}", log.display()));

    match timeout(limit, answers(server, socket)).await {
        Ok(Ok(true)) => Ok(()),
        Ok(Ok(false)) => Err(failed("it exited before it answered")),
        Ok(Err(error)) => Err(error),
        Err(_) => {
            // It fails only when the server has exited by itself.
            let _ = server.kill();
            Err(failed(&format!(
                "it was ended because it had not answered after {} seconds",
                limit.as_secs()
            )))
        }
    }
}

/// Waits until a server answers, or until `server` has exited and no other has
/// taken its place.
async fn answers(server: &mut Child, socket: &Path) -> Result<bool, Error> {
    let mut exited_at = None;
    loop {
        if exited_at.is_none() && matches!(server.try_wait(), Ok(Some(_))) {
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
    Ok(Restart {
        stop: stop().await?,
        start: start().await?,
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
            wtctl_exec::start_detached(Path::new("cat"), &[], Path::new("/"), streams).unwrap();

        let nowhere = Path::new("/nonexistent/server.sock");
        let limit = Duration::from_millis(200);
        let result = comes_up(&mut server, nowhere, Path::new("/log"), limit).await;

        assert!(matches!(result, Err(Error::ServerStartFailed(_))));
        assert_eq!(server.wait().unwrap().signal(), Some(9));
    }
}
