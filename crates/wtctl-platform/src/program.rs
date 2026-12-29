use std::fs::Metadata;
use std::io;
use std::os::unix::fs::PermissionsExt;

use rustix::io::Errno;

/// Whether somebody may run the file.
#[must_use]
pub fn is_executable(file: &Metadata) -> bool {
    file.permissions().mode() & 0o111 != 0
}

/// Whether a program could not be started because the system does not know what kind of
/// program it is, such as a script whose first line names no interpreter. macOS gives such a
/// script to the shell instead.
#[must_use]
pub fn is_unknown_program(error: &io::Error) -> bool {
    error.raw_os_error() == Some(Errno::NOEXEC.raw_os_error())
}
