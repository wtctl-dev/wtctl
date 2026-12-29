use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use rustix::io::{FdFlags, fcntl_setfd};
use wtctl_model::Id;

use crate::directories::create_private;
use crate::{ClaimError, Directories};

/// The folder of the locks of the environments, in the state directory.
const LOCKS: &str = "locks";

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
        Ok(try_lock(&file)?.then_some(Self { file }))
    }

    /// Blocks until no other command holds it.
    pub fn acquire(path: &Path) -> io::Result<Self> {
        let file = open(path)?;
        file.lock()?;
        Ok(Self { file })
    }

    /// Makes every program that this process starts from now on hold the lock too. It is free
    /// once all of them have ended, and not already when this process has.
    pub fn make_inheritable(&self) -> io::Result<()> {
        make_inheritable(&self.file)
    }
}

/// Held by the one command that may start, stop or remove the resources of an environment.
///
/// Every program that this process starts meanwhile holds it too, because such a program can go
/// on when this process is killed. So it is free once all of them have ended.
#[derive(Debug)]
pub struct EnvironmentLock {
    file: File,
}

impl EnvironmentLock {
    /// There is nothing when another command holds it.
    pub fn try_acquire(
        directories: &Directories,
        environment: &Id,
    ) -> Result<Option<Self>, ClaimError> {
        Self::with_file(directories, environment, |file| {
            if try_lock(&file)? {
                Self::held(file).map(Some)
            } else {
                Ok(None)
            }
        })
    }

    /// Blocks until no other command holds it. The environment can be gone by then.
    pub fn acquire(directories: &Directories, environment: &Id) -> Result<Self, ClaimError> {
        Self::with_file(directories, environment, |file| {
            file.lock()?;
            Self::held(file)
        })
    }

    /// Deletes the file of an environment that is gone. A command that waits for the lock still
    /// gets it.
    pub fn delete(directories: &Directories, environment: &Id) -> io::Result<()> {
        match fs::remove_file(Self::path(directories, environment)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            Ok(()) | Err(_) => Ok(()),
        }
    }

    fn with_file<T>(
        directories: &Directories,
        environment: &Id,
        lock: impl FnOnce(File) -> io::Result<T>,
    ) -> Result<T, ClaimError> {
        create_private(&directories.state.join(LOCKS))?;
        let path = Self::path(directories, environment);
        open(&path)
            .and_then(lock)
            .map_err(|source| ClaimError::Create { path, source })
    }

    fn held(file: File) -> io::Result<Self> {
        let lock = Self { file };
        make_inheritable(&lock.file)?;
        Ok(lock)
    }

    fn path(directories: &Directories, environment: &Id) -> PathBuf {
        directories.state.join(LOCKS).join(environment.to_string())
    }
}

/// Returns whether nobody else has the lock.
fn try_lock(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn make_inheritable(file: &File) -> io::Result<()> {
    Ok(fcntl_setfd(file, FdFlags::empty())?)
}

/// The file must not be deleted while anybody can need its lock. If it were, two processes could
/// each lock a different file of the same name.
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
    use std::thread;

    use rustix::io::fcntl_getfd;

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

    #[test]
    fn a_command_waits_for_the_first_one_and_its_programs() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("wtctl");
        let directories = Directories {
            runtime: state.clone(),
            state,
        };
        let [own, other] = ["k7m2x9qd", "p4n8r2tz"].map(|id| Id::parse(id).unwrap());
        let take = |id: &Id| EnvironmentLock::try_acquire(&directories, id).unwrap();

        let first = take(&own).unwrap();
        assert!(take(&other).is_some());
        // A program would get the open file. None is started here, because it would for a moment
        // have the files of the tests that run beside this one, and their locks.
        let flags = fcntl_getfd(&first.file).unwrap();
        assert!(!flags.contains(FdFlags::CLOEXEC));
        let program = first.file.try_clone().unwrap();
        drop(first);
        assert!(take(&own).is_none());

        let waiting = thread::spawn({
            let (directories, own) = (directories.clone(), own.clone());
            move || drop(EnvironmentLock::acquire(&directories, &own).unwrap())
        });
        drop(program);
        waiting.join().unwrap();

        for _ in 0..2 {
            EnvironmentLock::delete(&directories, &own).unwrap();
        }
        assert!(take(&own).is_some());
    }
}
