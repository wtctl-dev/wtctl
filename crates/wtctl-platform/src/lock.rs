use std::fs::{File, OpenOptions, TryLockError};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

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

/// Takes the lock on the file at `path`, which no other server may hold.
pub(crate) fn lock_file(path: PathBuf) -> Result<File, ClaimError> {
    // The file is never deleted. If it were, two servers could each lock a
    // different file of the same name.
    let locked = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)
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
}
