use std::io;
use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::{sleep, timeout};
use wtctl_model::{GeneratedValue, Rotation, Scope, WantedValue};
use wtctl_platform::{ConnectError, Directories, Stream};

use super::error::Error;
use crate::protocol::{self, Answer, Database, ErrorKind, Reply, Request};

/// How often a request is sent when the connection is reset.
const ATTEMPTS: usize = 3;

const RESET_PAUSE: Duration = Duration::from_millis(50);

const EXIT_LIMIT: Duration = Duration::from_secs(10);

/// A server that did what it was asked.
pub(super) struct Answered {
    /// The version of the server.
    pub(super) version: String,
    /// It was already stopping when it was asked.
    pub(super) stopping: bool,
    /// What it said of its database, if that was asked.
    pub(super) database: Option<Database>,
    /// The environments it was asked for.
    environments: Vec<String>,
    /// The values it was asked for.
    values: Vec<GeneratedValue>,
    /// The values it has replaced and removed, if it was asked to.
    rotation: Option<Rotation>,
    stream: Stream,
}

/// Sends one request to the server that listens on `socket`, and reads its
/// reply.
pub(super) async fn send(socket: &Path, request: Request) -> Result<Answered, Error> {
    let mut attempts = 1;
    let (reply, stream) = loop {
        match exchange(socket, &request).await {
            Ok(answered) => break answered,
            Err(Failure::Connect(ConnectError::NoListener)) => {
                return Err(Error::ServerNotRunning {
                    socket: socket.to_owned(),
                });
            }
            // A server that exits resets the connections it has not answered.
            // Connecting again tells whether one is still there.
            Err(failure) if failure.is_reset() && attempts < ATTEMPTS => {
                attempts += 1;
                sleep(RESET_PAUSE).await;
            }
            Err(failure) => return Err(unreachable(socket, &failure.to_string())),
        }
    };

    match reply.answer {
        Answer::Ok {
            stopping,
            database,
            environments,
            values,
            rotation,
        } => Ok(Answered {
            version: reply.version,
            stopping,
            database,
            environments,
            values,
            rotation,
            stream,
        }),
        Answer::Error {
            kind: ErrorKind::VersionMismatch,
        } => Err(Error::VersionMismatch {
            server: reply.version,
        }),
        Answer::Error {
            kind: ErrorKind::DatabaseFailed,
        } => Err(Error::DatabaseFailed {
            log: Directories::from_env()?.log(),
        }),
        Answer::Error {
            kind: ErrorKind::NoFreePort,
        } => Err(Error::NoFreePort),
    }
}

/// Sends a request about environments, and returns the IDs in the answer.
pub(super) async fn environments(request: Request) -> Result<Vec<String>, Error> {
    let socket = Directories::from_env()?.socket();
    Ok(send(&socket, request).await?.environments)
}

/// Asks for a new environment of `project`, and returns its ID.
pub(super) async fn create_environment(project: String, attempt: String) -> Result<String, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::CreateEnvironment { project, attempt };
    let created = send(&socket, request).await?.environments.pop();
    created.ok_or_else(|| unreachable(&socket, "its answer names no environment"))
}

/// Asks for values of the environment, which are made if they are missing. There
/// is nothing when the server does not know the environment.
pub(super) async fn make_values(
    environment: String,
    wanted: Vec<WantedValue>,
) -> Result<Option<Vec<GeneratedValue>>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::MakeValues {
        environment,
        wanted,
    };
    let answered = send(&socket, request).await?;
    Ok((!answered.environments.is_empty()).then_some(answered.values))
}

/// Asks to replace the values in the scope that are wanted, and to remove the
/// others in it. There is nothing when the server does not know the
/// environment.
pub(super) async fn rotate_values(
    environment: String,
    wanted: Vec<WantedValue>,
    scope: Scope,
) -> Result<Option<Rotation>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::RotateValues {
        environment,
        wanted,
        scope,
    };
    Ok(send(&socket, request).await?.rotation)
}

/// Asks for every value that the environment has.
pub(super) async fn values(environment: String) -> Result<Vec<GeneratedValue>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListValues { environment };
    Ok(send(&socket, request).await?.values)
}

/// The server has answered something that cannot be true.
pub(super) fn wrong_answer(reason: &str) -> Error {
    match Directories::from_env() {
        Ok(directories) => unreachable(&directories.socket(), reason),
        Err(error) => error.into(),
    }
}

impl Answered {
    /// Waits for the server to exit. A server that is stopping, or was asked to
    /// stop, keeps the connection open for as long as it lives.
    pub(super) async fn exited(mut self, socket: &Path) -> Result<(), Error> {
        // However the connection ends, the server is gone.
        match timeout(EXIT_LIMIT, self.stream.read_to_end(&mut Vec::new())).await {
            Ok(_) => Ok(()),
            Err(_) => Err(unreachable(
                socket,
                &format!(
                    "it is stopping, but has not exited after {} seconds",
                    EXIT_LIMIT.as_secs()
                ),
            )),
        }
    }
}

/// Why a request got no reply.
#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error(transparent)]
    Connect(#[from] ConnectError),
    #[error(transparent)]
    Exchange(#[from] protocol::Error),
}

impl Failure {
    /// The reset can show as early as while connecting.
    fn is_reset(&self) -> bool {
        let (Self::Connect(ConnectError::Other(error))
        | Self::Exchange(protocol::Error::Io(error))) = self
        else {
            return false;
        };
        matches!(
            error.kind(),
            io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
        )
    }
}

async fn exchange(socket: &Path, request: &Request) -> Result<(Reply, Stream), Failure> {
    let mut stream = wtctl_platform::connect(socket).await?;
    protocol::write_request(&mut stream, request).await?;
    let reply = protocol::read_reply(&mut stream).await?;
    Ok((reply, stream))
}

fn unreachable(socket: &Path, reason: &str) -> Error {
    Error::ServerUnreachable {
        socket: socket.to_owned(),
        reason: reason.to_owned(),
    }
}
