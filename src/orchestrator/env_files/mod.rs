//! Writes the variables of an environment into files such as `.env`.
//!
//! Which variables and which files is decided elsewhere. A file is replaced as a whole, whoever
//! wrote it before.

mod content;

use std::io;
use std::path::{Path, PathBuf};

use tokio::task::spawn_blocking;
use wtctl_platform::{put_private_file, read_private_file};

use super::way::{self, Blocked};
use super::workshop::Workshop;
pub(crate) use content::EnvFileContent;

/// What became of a file that is right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EnvFileWritten {
    Written,
    /// It was right already. Whoever watches it sees no change.
    Kept,
}

/// Why a file is not as it should be, and which file or folder is the reason.
#[derive(Debug)]
pub(crate) struct NotWritten {
    pub(crate) path: PathBuf,
    pub(crate) source: io::Error,
}

impl From<Blocked> for NotWritten {
    fn from(Blocked { path, source }: Blocked) -> Self {
        Self { path, source }
    }
}

/// Writes each text to its path, which starts at the root of the worktree. It stops at the first
/// one that cannot be written, and that one is as it was.
pub(crate) async fn write_env_files(
    worktree: PathBuf,
    files: Vec<(PathBuf, String)>,
) -> Result<Vec<EnvFileWritten>, NotWritten> {
    let root = worktree.clone();
    let writing = spawn_blocking(move || {
        let files = files.iter();
        let written = files.map(|(path, text)| write(&worktree, path, text));
        written.collect()
    });
    writing.await.unwrap_or_else(|cut_short| {
        Err(NotWritten {
            path: root,
            source: cut_short.into(),
        })
    })
}

fn write(worktree: &Path, path: &Path, text: &str) -> Result<EnvFileWritten, NotWritten> {
    way::check(worktree, path)?;
    let path = worktree.join(path);
    if is_right(&path, text) {
        return Ok(EnvFileWritten::Kept);
    }
    // Only now, because a worktree in which every file is right need not be writable.
    let workshop = Workshop::open(worktree).map_err(|source| NotWritten {
        path: Workshop::folder(worktree),
        source,
    })?;
    // The file holds secrets, and git may not ignore a draft that is next to it.
    put_private_file(&workshop.place("env"), &path, text.as_bytes())
        .map_err(|source| NotWritten { path, source })?;
    Ok(EnvFileWritten::Written)
}

/// Whether the file has this content. From now on, only this user can open it then.
fn is_right(path: &Path, text: &str) -> bool {
    let is_file = path.symlink_metadata().is_ok_and(|found| found.is_file());
    is_file && read_private_file(path).is_ok_and(|content| content == text.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::time::{Duration, SystemTime};

    use tempfile::TempDir;
    use wtctl_model::{LOCAL_FOLDER, WORKTREE_FOLDER};

    use super::*;

    fn worktree() -> TempDir {
        let worktree = tempfile::tempdir().unwrap();
        fs::create_dir_all(worktree.path().join(LOCAL_FOLDER)).unwrap();
        worktree
    }

    /// Writes `text` to `path`, and returns why that did not work.
    async fn write_one(worktree: &TempDir, path: &str) -> Result<EnvFileWritten, String> {
        let files = vec![(path.into(), "A=1\n".to_owned())];
        let written = write_env_files(worktree.path().to_owned(), files).await;
        // Whatever has happened, no draft with secrets is left.
        let mut left = fs::read_dir(worktree.path().join(LOCAL_FOLDER)).unwrap();
        assert!(left.next().is_none());
        let written = written.map_err(|NotWritten { path, source }| {
            let path = path.strip_prefix(worktree.path()).unwrap();
            format!("{}: {source}", path.display())
        });
        written.map(|written| written[0])
    }

    fn mode(path: &Path) -> u32 {
        path.metadata().unwrap().permissions().mode() & 0o777
    }

    #[tokio::test]
    async fn a_file_is_replaced_only_when_it_differs() {
        let worktree = worktree();
        let path = worktree.path().join(".env");
        fs::write(&path, "MINE=1\n").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        let written = write_one(&worktree, ".env").await;
        assert_eq!(written, Ok(EnvFileWritten::Written));
        assert_eq!(fs::read_to_string(&path).unwrap(), "A=1\n");
        assert_eq!(mode(&path), 0o600);

        let old = SystemTime::now() - Duration::from_secs(1_000_000);
        fs::File::open(&path).unwrap().set_modified(old).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        assert_eq!(write_one(&worktree, ".env").await, Ok(EnvFileWritten::Kept));
        assert_eq!(path.metadata().unwrap().modified().unwrap(), old);
        assert_eq!(mode(&path), 0o600);
    }

    #[tokio::test]
    async fn the_folder_for_drafts_is_needed_only_to_write() {
        let worktree = tempfile::tempdir().unwrap();
        // Nothing can be made in it, whoever runs this.
        fs::write(worktree.path().join(WORKTREE_FOLDER), "").unwrap();
        fs::write(worktree.path().join(".env"), "A=1\n").unwrap();
        let write = |path: &str| {
            let files = vec![(path.into(), "A=1\n".to_owned())];
            write_env_files(worktree.path().to_owned(), files)
        };
        assert_eq!(write(".env").await.unwrap(), [EnvFileWritten::Kept]);
        let NotWritten { path, .. } = write(".env.local").await.unwrap_err();
        assert_eq!(path, worktree.path().join(".wtctl/local/copies"));
    }

    #[tokio::test]
    async fn nothing_is_written_through_a_link() {
        let worktree = worktree();
        let elsewhere = tempfile::tempdir().unwrap();
        let theirs = elsewhere.path().join(".env");
        // A link is replaced, even when the file it leads to would be right.
        fs::write(&theirs, "A=1\n").unwrap();
        symlink(&theirs, worktree.path().join(".env")).unwrap();
        symlink(elsewhere.path(), worktree.path().join("web")).unwrap();

        let written = write_one(&worktree, ".env").await;
        assert_eq!(written, Ok(EnvFileWritten::Written));
        assert!(!worktree.path().join(".env").is_symlink());
        let written = write_one(&worktree, "web/.env.local").await;
        assert_eq!(written, Err("web: it is a symbolic link".to_owned()));
        assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "A=1\n");
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_written_is_named() {
        let worktree = worktree();
        fs::create_dir(worktree.path().join(".env")).unwrap();
        for path in [".env", "confg/.env"] {
            let error = write_one(&worktree, path).await.unwrap_err();
            assert!(error.starts_with(path), "{error}");
        }
    }
}
