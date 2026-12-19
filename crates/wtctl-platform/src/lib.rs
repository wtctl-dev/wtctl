//! Everything that differs between operating systems: where wtctl keeps its
//! files, the lock that keeps a second server out, the local endpoint that
//! only its owner can use, the signals that ask a program to stop, and what
//! makes a program independent of whoever started it.
//!
//! It knows nothing about what is said over the endpoint, and it does not
//! print.

mod detach;
mod directories;
mod endpoint;
mod lock;
mod log_file;
mod signals;

pub use detach::detach;
pub use directories::{Directories, NoDirectories};
pub use endpoint::{Caller, ConnectError, Listener, Stream, connect};
pub use lock::ServerLock;
pub use log_file::open_log;
pub use signals::StopSignals;

use std::io;
use std::path::PathBuf;

/// Why a server could not take its place as the user's one server.
#[derive(Debug, thiserror::Error)]
pub enum ClaimError {
    #[error("a server is already running for this user")]
    AlreadyRunning,
    #[error("cannot create {}: {source}", path.display())]
    Create { path: PathBuf, source: io::Error },
    #[error("cannot use {}: it belongs to another user", path.display())]
    NotOwned { path: PathBuf },
    #[error(
        "cannot create {}: the path of a socket must be shorter than {limit} bytes; \
         point XDG_RUNTIME_DIR at a shorter path",
        path.display()
    )]
    PathTooLong { path: PathBuf, limit: usize },
}
