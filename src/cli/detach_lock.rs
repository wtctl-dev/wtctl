//! Keeps other commands out of a worktree while `wtctl detach` works in it. The steps of its
//! hooks can delete files there, which must not be those of the next session.

use std::io;
use std::path::{Path, PathBuf};

use wtctl_platform::WorktreeLock;

use super::error::Error;
use super::folder::{self, failed, refuse_link};

const FILE: &str = "detach.lock";

/// Held by the one `wtctl detach` that may change the worktree.
pub(super) struct DetachLock {
    path: PathBuf,
    /// There is none in a worktree without a folder of wtctl, where there is nothing to remove.
    lock: Option<WorktreeLock>,
}

impl DetachLock {
    pub(super) fn take(root: &Path) -> Result<Self, Error> {
        let path = path(root)?;
        let lock = match WorktreeLock::try_acquire(&path) {
            Ok(Some(lock)) => Some(lock),
            Ok(None) => {
                let worktree = root.to_owned();
                return Err(Error::DetachRunning { worktree });
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(failed("lock", path, error)),
        };
        Ok(Self { path, lock })
    }

    /// From now on, every program that this process starts holds the lock too. If `wtctl detach`
    /// is killed, a step can go on without it.
    pub(super) fn share_with_programs(&self) -> Result<(), Error> {
        let shared = self
            .lock
            .iter()
            .try_for_each(WorktreeLock::make_inheritable);
        shared.map_err(|error| failed("lock", self.path.clone(), error))
    }
}

/// Fails while `wtctl detach` works in the worktree.
pub(super) fn refuse_during_detach(root: &Path) -> Result<(), Error> {
    // Taking the lock would create the file.
    if path(root)?.exists() {
        DetachLock::take(root)?;
    }
    Ok(())
}

fn path(root: &Path) -> Result<PathBuf, Error> {
    let path = folder::locate(root)?.join(FILE);
    refuse_link(&path)?;
    Ok(path)
}
