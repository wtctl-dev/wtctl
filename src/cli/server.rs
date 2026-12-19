use std::fmt;

use serde::Serialize;
use wtctl_platform::Directories;

use super::client;
use super::error::Error;
use crate::protocol::Request;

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
