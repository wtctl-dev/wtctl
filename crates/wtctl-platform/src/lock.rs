use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use rustix::io::{FdFlags, fcntl_setfd};

use crate::directories::create_private;
use crate::{ClaimError, Directories};

/// Held by the one server that owns the state directory. The operating system
/// frees it when the process ends, however it ends.
#[derive(Debug)]
pub struct ServerLock {
    _file: File,
}

impl ServerLock {
    pub fn acquire(directories: &Directories) -> Result<Self, ClaimError> {
        create_private(&directories.state)?;
        Ok(Self {
            _file: lock_file(directories.state.join("server.lock"))?,
        })
    }
}

/// Held by the one command that may turn auto-start on or off.
#[derive(Debug)]
pub struct AutoStartLock {
    _file: File,
}

impl AutoStartLock {
    /// Blocks until no other command holds it. A user has one registration, so
    /// every command has to pass the same `directories`.
    pub fn acquire(directories: &Directories) -> Result<Self, ClaimError> {
        create_private(&directories.state)?;
        let path = directories.state.join("auto-start.lock");
        match open(&path).and_then(|file| file.lock().map(|()| file)) {
            Ok(file) => Ok(Self { _file: file }),
            Err(source) => Err(ClaimError::Create { path, source }),
        }
    }
}

/// Held by the one command that may do something in a worktree, such as handing it out.
#[derive(Debug)]
pub struct WorktreeLock {
    file: File,
}

impl WorktreeLock {
    /// Takes the lock on the file at `path`, whose folder has to be there. There is nothing
    /// when another command holds it.
    pub fn try_acquire(path: &Path) -> io::Result<Option<Self>> {
        let file = open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// Makes every program that this process starts from now on hold the lock too. It is free
    /// once all of them have ended, and not already when this process has.
    pub fn make_inheritable(&self) -> io::Result<()> {
        Ok(fcntl_setfd(&self.file, FdFlags::empty())?)
    }
}

/// The file is never deleted. If it were, two processes could each lock a
/// different file of the same name.
fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
}

/// Takes the lock on the file at `path`, which no other server may hold.
pub(crate) fn lock_file(path: PathBuf) -> Result<File, ClaimError> {
    let locked = open(&path)
        .map_err(TryLockError::Error)
        .and_then(|file| file.try_lock().map(|()| file));

    locked.map_err(|error| match error {
        TryLockError::WouldBlock => ClaimError::AlreadyRunning,
        TryLockError::Error(source) => ClaimError::Create { path, source },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_lock_is_held_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let directories = Directories {
            state: dir.path().join("wtctl"),
            runtime: dir.path().join("wtctl"),
        };

        let first = ServerLock::acquire(&directories).unwrap();
        assert!(matches!(
            ServerLock::acquire(&directories),
            Err(ClaimError::AlreadyRunning)
        ));

        drop(first);
        ServerLock::acquire(&directories).unwrap();
    }

    #[test]
    fn a_second_command_does_not_wait_for_a_worktree() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pool.lock");

        let first = WorktreeLock::try_acquire(&path).unwrap();
        assert!(first.is_some());
        assert!(WorktreeLock::try_acquire(&path).unwrap().is_none());

        drop(first);
        assert!(WorktreeLock::try_acquire(&path).unwrap().is_some());
    }
}
