use std::path::PathBuf;

use wtctl_model::ErrorCode;
use wtctl_platform::NoDirectories;

/// Any failure a command can report.
#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("{message}")]
    Usage { message: String, advice: Advice },

    #[error("no server is running at {}; run `wtctl server start` to start one", socket.display())]
    ServerNotRunning { socket: PathBuf },

    #[error("cannot reach the server at {}: {reason}", socket.display())]
    ServerUnreachable { socket: PathBuf, reason: String },

    /// Without directories there is no telling where a server would listen.
    #[error(transparent)]
    NoDirectories(#[from] NoDirectories),

    #[error(
        "this is wtctl {}, but the running server is version {server}; \
         run `wtctl server restart` to replace it",
        env!("CARGO_PKG_VERSION")
    )]
    VersionMismatch { server: String },

    /// A server was started apart from this process, and did not come up.
    #[error("the server did not start: {0}")]
    ServerStartFailed(String),

    #[error("the service manager cannot be reached: {0}")]
    AutoStartUnavailable(String),

    #[error("{0}")]
    AutoStartFailed(String),

    /// The server that this process ran has failed.
    #[error("{message}")]
    Server { code: ErrorCode, message: String },
}

/// What a person is shown about a command line wtctl cannot accept. It is
/// never part of the JSON output.
#[derive(Debug)]
pub(super) enum Advice {
    /// Follows the error.
    Hint(String),
    /// Takes the place of the error.
    Help(String),
}

impl Error {
    pub(super) fn code(&self) -> ErrorCode {
        match self {
            Self::Usage { .. } => ErrorCode::Usage,
            Self::ServerNotRunning { .. } => ErrorCode::ServerNotRunning,
            Self::ServerUnreachable { .. } | Self::NoDirectories(_) => ErrorCode::ServerUnreachable,
            Self::ServerStartFailed(_) => ErrorCode::ServerStartFailed,
            Self::VersionMismatch { .. } => ErrorCode::VersionMismatch,
            Self::AutoStartUnavailable(_) => ErrorCode::AutoStartUnavailable,
            Self::AutoStartFailed(_) => ErrorCode::AutoStartFailed,
            Self::Server { code, .. } => *code,
        }
    }
}
