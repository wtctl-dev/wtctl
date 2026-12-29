//! Everything that differs between operating systems: where the home folder and the settings of
//! the user are, and where wtctl keeps its files, the locks that keep out a second server, a
//! second lease of one worktree and a second command that starts or stops what an environment
//! runs, the local endpoint that only its owner can use, the signals that ask a program to
//! stop, what makes a program independent of whoever started it, how a program takes the place
//! of this one, how to find out whether a port is in use, and what it takes to have the server
//! started at login. It also holds the number that tells a file from its copy, the form that a
//! path has outside wtctl, files that only their owner can open, how to ask on a terminal for
//! what it must not show, how to leave one as it was after a list, and how to discard what was
//! typed there before a question. And it copies files, sharing their data with the original
//! where the file system can, and removes folders that are not writable. It can also tell which
//! files are programs.
//!
//! It knows nothing about what is said over the endpoint, and it does not
//! print.

mod auto_start;
mod copy;
mod detach;
mod directories;
mod endpoint;
mod file_number;
mod hidden_cursor;
mod hidden_input;
mod lock;
mod log_file;
mod path;
mod port;
mod private_file;
mod program;
mod remove;
mod replace;
mod signals;
mod terminal;
mod typed_ahead;

pub use auto_start::{Content, ContentError, Harmless, Invocation, Registration};
pub use copy::{
    CopiedFile, copy_file, copy_link, copy_modified, create_folder_like, create_private_folder,
    make_folder_writable,
};
pub use detach::detach;
pub use directories::{Directories, NoDirectories, home, user_settings};
pub use endpoint::{Caller, ConnectError, Listener, Stream, connect};
pub use file_number::file_number;
pub use hidden_cursor::HiddenCursor;
pub use hidden_input::{AskError, HiddenInput};
pub use lock::{AutoStartLock, EnvironmentLock, ServerLock, WorktreeLock};
pub use log_file::open_log;
pub use path::path_from_bytes;
pub use port::is_port_in_use;
pub use private_file::{
    create_private_file, put_private_file, read_private_file, write_private_file,
};
pub use program::{is_executable, is_unknown_program};
pub use remove::remove_all;
pub use replace::replace;
pub use signals::StopSignals;
pub use typed_ahead::discard_typed_ahead;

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
