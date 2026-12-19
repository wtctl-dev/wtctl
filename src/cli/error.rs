use std::path::PathBuf;

use wtctl_model::ErrorCode;
use wtctl_platform::NoDirectories;

/// Any failure a command can report.
#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("{message}")]
    Usage { message: String, advice: Advice },

    #[error("no server is running at {}; run `wtctl server` to start one", socket.display())]
    ServerNotRunning { socket: PathBuf },

    #[error("cannot reach the server at {}: {reason}", socket.display())]
    ServerUnreachable { socket: PathBuf, reason: String },

    /// Without directories there is no telling where a server would listen.
    #[error(transparent)]
    NoDirectories(#[from] NoDirectories),

    #[error(
        "this is wtctl {}, but the running server is version {server}; \
         stop it with `wtctl server stop`, then run `wtctl server` again",
        env!("CARGO_PKG_VERSION")
    )]
    VersionMismatch { server: String },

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
            Self::VersionMismatch { .. } => ErrorCode::VersionMismatch,
            Self::Server { code, .. } => *code,
        }
    }
}
