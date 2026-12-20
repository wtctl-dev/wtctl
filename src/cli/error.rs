use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

use wtctl_config::{Problem, ReadError};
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

    #[error("this folder is not in a git worktree; run the command inside your project")]
    NotInWorktree,

    #[error("{0}")]
    GitFailed(String),

    #[error(
        "there is no branch `{name}`, neither here nor on `origin`; \
         set the base branch with `--base-branch <name>`"
    )]
    BaseBranchNotFound { name: String },

    #[error("{0}")]
    ConfigExists(String),

    #[error("cannot create {}: {source}", path.display())]
    ConfigWriteFailed { path: PathBuf, source: io::Error },

    #[error("{0}; run `wtctl init` to create one, or switch to a branch that has it")]
    ConfigNotFound(ReadError),

    /// There is at least one problem.
    #[error("{}", summary(.0))]
    ConfigInvalid(Vec<Problem>),

    #[error("{0}")]
    NamespaceNotFound(String),

    #[error(
        "{} is not attached; run `wtctl attach` to give it an environment",
        worktree.display()
    )]
    NotAttached { worktree: PathBuf },

    #[error(
        "{} counts as a copy: its `.wtctl` folder was copied from another worktree, or was \
         recreated, as by `git stash --all`; run `wtctl attach --override` to give it an \
         environment of its own",
        worktree.display()
    )]
    WorktreeCopied { worktree: PathBuf },

    #[error("cannot {action} {}: {source}", path.display())]
    EnvironmentFileFailed {
        /// What could not be done, such as "read".
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },

    /// A server in the foreground writes its log on standard error instead.
    #[error(
        "the server could not use its database; the reason is in its log, {}, \
         or in the terminal where `wtctl server` runs",
        log.display()
    )]
    DatabaseFailed { log: PathBuf },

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
            Self::NotInWorktree => ErrorCode::NotInWorktree,
            Self::GitFailed(_) => ErrorCode::GitFailed,
            Self::BaseBranchNotFound { .. } => ErrorCode::BaseBranchNotFound,
            Self::ConfigExists(_) => ErrorCode::ConfigExists,
            Self::ConfigWriteFailed { .. } => ErrorCode::ConfigWriteFailed,
            Self::ConfigNotFound(_) => ErrorCode::ConfigNotFound,
            Self::ConfigInvalid(_) => ErrorCode::ConfigInvalid,
            Self::NamespaceNotFound(_) => ErrorCode::NamespaceNotFound,
            Self::NotAttached { .. } => ErrorCode::NotAttached,
            Self::WorktreeCopied { .. } => ErrorCode::WorktreeCopied,
            Self::EnvironmentFileFailed { .. } => ErrorCode::EnvironmentFileFailed,
            Self::DatabaseFailed { .. } => ErrorCode::DatabaseFailed,
            Self::Server { code, .. } => *code,
        }
    }
}

impl From<ReadError> for Error {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::NotFound(_) => Self::ConfigNotFound(error),
            ReadError::Invalid(problems) => Self::ConfigInvalid(problems),
        }
    }
}

/// Many readers look at the first line only, so a single problem is in it.
fn summary(problems: &[Problem]) -> String {
    if let [problem] = problems {
        return problem.to_string();
    }
    let mut files: Vec<_> = problems.iter().map(|p| p.file.as_str()).collect();
    files.dedup();
    let (configs, have) = if files.len() == 1 {
        ("config", "has")
    } else {
        ("configs", "have")
    };
    let files = files.join(" and ");
    format!("the {configs} {files} {have} {} problems", problems.len())
}

/// Tells the failure of another program in that program's own words, which are
/// what it wrote on standard error.
pub(super) fn program_failure(program: &str, status: ExitStatus, words: &str) -> String {
    let words: Vec<_> = words.split_whitespace().collect();
    if words.is_empty() {
        format!("`{program}` failed with {status}")
    } else {
        format!("`{program}` said: {}", words.join(" "))
    }
}
