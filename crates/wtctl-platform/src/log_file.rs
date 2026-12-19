use std::fs::{self, File, OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

use crate::directories::create_private;
use crate::{ClaimError, Directories, ServerLock};

const SIZE_LIMIT: u64 = 1024 * 1024;

/// Opens the log file for a server that is about to start. A log that has
/// grown large is moved aside first. A server never does that itself, so it
/// needs no code for log files.
pub fn open_log(directories: &Directories) -> Result<File, ClaimError> {
    create_private(&directories.state)?;

    let path = directories.log();
    let is_large = || match fs::metadata(&path) {
        Ok(log) => Ok(log.len() > SIZE_LIMIT),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    };
    let open = || -> io::Result<File> {
        // The lock keeps the log of a running server in its place, and lets
        // only one of several start commands move a large one. The others find
        // a small one when they look again.
        if is_large()?
            && let Ok(_lock) = ServerLock::acquire(directories)
            && is_large()?
        {
            fs::rename(&path, directories.state.join("server.log.old"))?;
        }
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&path)?;
        // The file may have been there already, with another mode.
        file.set_permissions(Permissions::from_mode(0o600))?;
        Ok(file)
    };
    open().map_err(|source| ClaimError::Create {
        path: path.clone(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn only_a_large_log_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let directories = Directories {
            state: dir.path().to_owned(),
            runtime: dir.path().to_owned(),
        };
        let log = directories.log();
        let old = dir.path().join("server.log.old");
        let large = "x".repeat(1024 * 1024 + 1);

        fs::write(&log, "small\n").unwrap();
        let mut file = open_log(&directories).unwrap();
        file.write_all(b"appended\n").unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "small\nappended\n");
        assert!(!old.exists());

        fs::write(&old, "older").unwrap();
        fs::write(&log, &large).unwrap();
        let running = ServerLock::acquire(&directories).unwrap();
        open_log(&directories).unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "older");

        drop(running);
        open_log(&directories).unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "");
        assert_eq!(fs::read_to_string(&old).unwrap(), large);
    }
}
