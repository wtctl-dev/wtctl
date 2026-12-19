/// The kind of a failure, as callers see it.
///
/// The text and the exit status of a code are a public contract: scripts and
/// agents act on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// wtctl cannot accept the command line.
    Usage,
    /// The command needs the server, and none is running.
    ServerNotRunning,
    ServerAlreadyRunning,
    ServerStartFailed,
    /// Something holds the socket, but no answer came from it, so whether a
    /// server is running cannot be told.
    ServerUnreachable,
    /// The CLI and the running server are different versions of wtctl.
    VersionMismatch,
}

impl ErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usage => "usage",
            Self::ServerNotRunning => "server_not_running",
            Self::ServerAlreadyRunning => "server_already_running",
            Self::ServerStartFailed => "server_start_failed",
            Self::ServerUnreachable => "server_unreachable",
            Self::VersionMismatch => "version_mismatch",
        }
    }

    /// 2 is only for a command line wtctl cannot accept. Every other failure
    /// is 1, and its code tells the caller which one it is.
    #[must_use]
    pub const fn exit_status(self) -> u8 {
        match self {
            Self::Usage => 2,
            Self::ServerNotRunning
            | Self::ServerAlreadyRunning
            | Self::ServerStartFailed
            | Self::ServerUnreachable
            | Self::VersionMismatch => 1,
        }
    }
}
