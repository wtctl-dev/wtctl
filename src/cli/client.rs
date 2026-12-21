use std::io;
use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::{sleep, timeout};
use wtctl_model::{EnvironmentRecord, GeneratedValue, ListedValue, Rotation, Scope, WantedValue};
use wtctl_platform::{ConnectError, Directories, Stream};

use super::error::Error;
use crate::protocol::{self, Answer, Asker, Database, ErrorKind, Reply, Request};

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
    /// What it keeps of the environments it was asked about.
    records: Vec<EnvironmentRecord>,
    /// The values it was asked to make.
    values: Vec<GeneratedValue>,
    /// The values it was asked to list.
    listed: Vec<ListedValue>,
    /// The values it has replaced and removed, if it was asked to.
    rotation: Option<Rotation>,
    /// The request was sent again, after a connection that may have carried it
    /// was reset. A server may have carried it out then, and its answer was lost.
    is_repeat: bool,
    stream: Stream,
}

/// What came of a request to remove an environment.
pub(super) enum Removal {
    Removed(EnvironmentRecord),
    NotFound,
    /// The server had no such environment when the request was sent again. Most
    /// likely, the first request removed it, and its answer was lost.
    NotFoundOnRepeat,
}

/// Sends one request to the server that listens on `socket`, and reads its
/// reply.
pub(super) async fn send(socket: &Path, request: Request) -> Result<Answered, Error> {
    let mut attempts = 1;
    let mut is_repeat = false;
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
                // Before it connects, no server can have seen the request.
                is_repeat |= matches!(failure, Failure::Exchange(_));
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
            records,
            values,
            listed,
            rotation,
        } => Ok(Answered {
            version: reply.version,
            stopping,
            database,
            environments,
            records,
            values,
            listed,
            rotation,
            is_repeat,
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

/// Asks whether the server knows the environment.
pub(super) async fn find_environment(environment: String, asker: Asker) -> Result<bool, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::FindEnvironment { environment, asker };
    Ok(!send(&socket, request).await?.environments.is_empty())
}

/// What the server keeps of every environment of `project`, or of every project
/// without one.
pub(super) async fn list_environments(
    project: Option<String>,
) -> Result<Vec<EnvironmentRecord>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListEnvironments { project };
    Ok(send(&socket, request).await?.records)
}

/// Asks to remove the environment. When it was there, the answer holds what the
/// server kept of it.
pub(super) async fn remove_environment(environment: String) -> Result<Removal, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::RemoveEnvironment { environment };
    let mut answered = send(&socket, request).await?;
    Ok(match answered.records.pop() {
        Some(record) => Removal::Removed(record),
        None if answered.is_repeat => Removal::NotFoundOnRepeat,
        None => Removal::NotFound,
    })
}

/// Asks for a new environment of `project`, and returns its ID. `path` is the
/// root of the worktree.
pub(super) async fn create_environment(
    project: String,
    attempt: String,
    path: String,
) -> Result<String, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::CreateEnvironment {
        project,
        attempt,
        path,
    };
    let created = send(&socket, request).await?.environments.pop();
    created.ok_or_else(|| unreachable(&socket, "its answer names no environment"))
}

/// Asks for values of the environment, which are made if they are missing. There
/// is nothing when the server does not know the environment. `path` is the root
/// of the worktree, which only `attach` sends.
pub(super) async fn make_values(
    environment: String,
    wanted: Vec<WantedValue>,
    path: Option<String>,
) -> Result<Option<Vec<GeneratedValue>>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::MakeValues {
        environment,
        wanted,
        path,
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

/// Asks for every value that the environment has. A secret comes without its text.
pub(super) async fn values(environment: String) -> Result<Vec<ListedValue>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListValues { environment };
    Ok(send(&socket, request).await?.listed)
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
