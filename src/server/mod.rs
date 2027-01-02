//! The background side of wtctl: the socket listener, and the jobs that run
//! with nobody present.
//!
//! The server never creates a worktree or a resource, never starts or stops a
//! container, and never copies data. It keeps the skill for coding agents up to
//! date where somebody has installed it, and looks for a newer
//! version of wtctl. This module never uses `cli`: what the
//! two share lives in `orchestrator` and `protocol`.

mod connection;
mod log;
mod skills;
mod version_check;

use std::future::ready;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::{Instant, interval, sleep, sleep_until};
use tracing::{info, warn};
use wtctl_model::ErrorCode;
use wtctl_platform::{
    Caller, ClaimError, Directories, Listener, NoDirectories, ServerLock, StopSignals,
};
use wtctl_registry::{Files, OpenError, Reason, Registry};

/// How long to wait after the system fails to hand over a connection, for
/// example because too many files are open, so that the server does not spin.
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

/// How long the requests in flight may hold up the server's exit. It is as long
/// as a caller may take to send its request, and shorter than a stop command
/// waits for the exit.
const STOP_LIMIT: Duration = Duration::from_secs(5);

/// How often the server checks that callers can still find it. With
/// `STOP_LIMIT`, it is how long a server without its socket can live on.
const SOCKET_CHECK: Duration = Duration::from_secs(5);

/// Why the server could not start, or ended although nobody asked it to.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error(transparent)]
    Directories(#[from] NoDirectories),
    #[error(transparent)]
    Claim(#[from] ClaimError),
    #[error(transparent)]
    Registry(#[from] OpenError),
    #[error("cannot listen for signals: {0}")]
    Signals(io::Error),
    #[error("the socket {} was removed or replaced", .0.display())]
    SocketLost(PathBuf),
}

impl Error {
    pub(crate) fn code(&self) -> ErrorCode {
        match self {
            Self::Claim(ClaimError::AlreadyRunning) => ErrorCode::ServerAlreadyRunning,
            Self::SocketLost(_) => ErrorCode::ServerSocketLost,
            Self::Registry(OpenError::Database {
                reason: Reason::TooNew { .. },
                ..
            }) => ErrorCode::DatabaseTooNew,
            Self::Directories(_) | Self::Claim(_) | Self::Registry(_) | Self::Signals(_) => {
                ErrorCode::ServerStartFailed
            }
        }
    }
}

/// Runs the server until it is asked to stop. The process must exit when this
/// returns.
pub(crate) async fn run() -> Result<(), Error> {
    log::init();
    let directories = Arc::new(Directories::from_env()?);
    // Before there is a socket, so that a signal can never leave one behind.
    let mut signals = StopSignals::new().map_err(Error::Signals)?;
    let lock = ServerLock::acquire(&directories)?;
    let listener = Listener::bind(lock, &directories)?;
    // Opening the database can take a while. The socket comes first, so that a
    // caller waits for an answer, and does not conclude that no server is there.
    let files = Files {
        database: directories.database(),
        key: directories.key(),
    };
    let registry = Arc::new(Registry::open(files).await?);
    if registry.has_new_key() {
        info!(
            "made a new key for the vault, {}",
            directories.key().display()
        );
    }
    // Before the first answer, so that whoever has started this server finds the new skill.
    skills::refresh().await;
    info!("listening on {}", listener.path().display());

    // Nothing waits for it, and it ends with the process.
    tokio::spawn(version_check::run(Arc::clone(&directories)));

    let mut connections = JoinSet::new();
    let mut waiting_for_exit = Vec::new();
    let mut deadline = None;
    let mut lost = None;
    let mut socket_checks = interval(SOCKET_CHECK);
    loop {
        tokio::select! {
            // In this order, so that callers who keep coming cannot put off
            // the end, and the last branch is taken only when nobody waits.
            biased;

            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => break,
            signal = signals.received(), if deadline.is_none() => {
                info!("stopping: received the {signal} signal");
                deadline = Some(Instant::now() + STOP_LIMIT);
            }
            // A server that nobody can find would hold its lock for good, and so
            // keep every new server out.
            _ = socket_checks.tick(), if deadline.is_none() => {
                if listener.is_lost() {
                    warn!("stopping: the socket was removed or replaced");
                    lost = Some(listener.path().to_owned());
                    deadline = Some(Instant::now() + STOP_LIMIT);
                }
            }
            // Only an empty set may fail the pattern. Any other failure would
            // leave the remaining connections unwatched until the next event.
            Some(ended) = connections.join_next() => {
                if let Ok(Some(stream)) = ended {
                    waiting_for_exit.push(stream);
                    if deadline.is_none() {
                        info!("stopping: a stop command asked for it");
                        deadline = Some(Instant::now() + STOP_LIMIT);
                    }
                }
            }
            // This goes on while the server is stopping. A caller that could
            // connect but got no answer could not tell what had happened.
            caller = listener.accept() => match caller {
                Ok(Caller::Owner(stream)) => {
                    let registry = Arc::clone(&registry);
                    let directories = Arc::clone(&directories);
                    let is_stopping = deadline.is_some();
                    let answer = connection::handle(stream, registry, directories, is_stopping);
                    connections.spawn(answer);
                }
                Ok(Caller::Other) => warn!("refused a connection from another user"),
                Ok(Caller::Gone) => {}
                Err(error) => {
                    warn!("could not accept a connection: {error}");
                    sleep(ACCEPT_PAUSE).await;
                }
            },
            () = ready(()), if deadline.is_some() && connections.is_empty() => break,
        }
    }
    drop(listener);

    // To a service manager, only a failure is a reason to start the server again.
    let ended = match lost {
        Some(path) if waiting_for_exit.is_empty() => Err(Error::SocketLost(path)),
        _ => Ok(()),
    };

    // A caller that waits takes the end of its connection to mean that the server
    // has exited. Only the end of the process may close it.
    for stream in waiting_for_exit {
        std::mem::forget(stream);
    }
    ended
}
