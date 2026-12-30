use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use wtctl_config::WorktreeFolder;
use wtctl_platform::{WorktreeLock, file_number};

use super::super::error::Error;
use super::super::folder::{self, POOL_LOCK, WORKTREES, failed, refuse_link};
use super::super::git::{self, Listed};
use super::super::output;
use super::Pooled;
use super::mark::Mark;

/// A worktree of the pool that is not leased and has no unfinished work. No other command hands
/// it out for as long as this is there.
pub(in crate::cli) struct Free {
    pub(in crate::cli) worktree: Pooled,
    pub(in crate::cli) is_new: bool,
    _lock: WorktreeLock,
}

impl Free {
    /// Takes the worktree with this root, unless it is no such one, another command is about to
    /// hand it out, or it cannot be read.
    pub(in crate::cli) async fn take(root: &Path) -> Option<Self> {
        // Git would take the folder for a part of the main checkout, and change what is there.
        if !git::is_repository(root) {
            return None;
        }
        // Without this look, the file for the lock would be made in the worktrees of other tools.
        // And one that is not free would seem to be taken for as long as this looks at it.
        Self::find(root).await?;
        let lock = lock(&folder::locate(root).ok()?).ok()??;
        // Another command can have had it until now.
        let worktree = Self::find(root).await?;
        Some(Self {
            worktree,
            is_new: false,
            _lock: lock,
        })
    }

    async fn find(root: &Path) -> Option<Pooled> {
        let worktree = Pooled::find(root).ok()??;
        let is_free = !worktree.is_leased().ok()? && worktree.unfinished().await.ok()?.is_none();
        is_free.then_some(worktree)
    }

    /// Whether another command has this worktree of the pool in its hands. It has no environment
    /// yet then, and is about to get one.
    pub(super) fn is_taken(root: &Path) -> Result<bool, Error> {
        Ok(lock(&folder::locate(root)?)?.is_none())
    }

    /// Creates a worktree at a commit, without a branch. `folder` is where the config wants it,
    /// and `listed` are the worktrees that git knows already.
    pub(in crate::cli) async fn create(
        main_checkout: &Path,
        folder: Option<&WorktreeFolder>,
        listed: &[Listed],
        commit: &str,
    ) -> Result<Self, Error> {
        let folder = create_folder(main_checkout, folder)?;
        let new = NewFolder::create(&folder, main_checkout, listed)?;
        output::progress(&format!("creating the worktree {}", new.path.display()));
        match Self::fill(&new, commit).await {
            Ok(free) => Ok(free),
            Err(error) => {
                // Git can have created it, as when a hook of the repository fails after that. It
                // would be there for good, because it does not belong to the pool.
                new.delete().await;
                Err(error)
            }
        }
    }

    /// Deletes a worktree that this command has created. Nobody has worked in it.
    pub(in crate::cli) async fn discard(self) {
        // The lock is held until it is gone, so that nobody takes it. After that, the folder can be
        // that of another command.
        let _ = git::remove_worktree(&self.worktree.root).await;
    }

    /// Makes a worktree of the pool out of an empty folder.
    async fn fill(new: &NewFolder, commit: &str) -> Result<Self, Error> {
        let root = &new.path;
        git::add_worktree(root, commit, || new.is_there()).await?;
        let folder = folder::open(root)?;
        let lock = lock(&folder)?.ok_or_else(|| {
            let in_use = io::ErrorKind::WouldBlock.into();
            failed("lock", folder.join(POOL_LOCK), in_use)
        })?;
        let mark = Mark {
            free_at: commit.to_owned(),
        };
        // From here on, other commands see that it belongs to the pool.
        mark.write(root)?;
        Ok(Self {
            worktree: Pooled {
                root: root.to_owned(),
                mark,
            },
            is_new: true,
            _lock: lock,
        })
    }
}

/// The folder that a new worktree is made in.
struct NewFolder {
    path: PathBuf,
    /// Tells it from another one at the same path. It has to stay open, because the file system
    /// can give the number of a deleted folder to the next one.
    opened: File,
}

impl NewFolder {
    /// Creates it with the lowest number that is not taken.
    fn create(folder: &Path, main_checkout: &Path, listed: &[Listed]) -> Result<Self, Error> {
        let mut number = 0_u64;
        loop {
            number += 1;
            let mut name = main_checkout.file_name().map_or_default(OsString::from);
            name.push(format!("-{number}"));
            let path = folder.join(name);
            // Git refuses a path that it still lists, also when the folder was deleted.
            if listed.iter().any(|listed| listed.path == path) {
                continue;
            }
            // Only one command can create it.
            match fs::create_dir(&path) {
                Ok(()) => {
                    let opened = File::open(&path).map_err(|error| {
                        let _ = fs::remove_dir(&path);
                        failed("open", path.clone(), error)
                    })?;
                    return Ok(Self { path, opened });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(failed("create", path, error)),
            }
        }
    }

    /// Deletes it, with the worktree if there is one.
    async fn delete(self) {
        if self.is_there() {
            let _ = git::remove_worktree(&self.path).await;
        }
        // Without a worktree, git has left it there.
        if self.is_there() {
            let _ = fs::remove_dir(&self.path);
        }
    }

    /// Whether the folder at the path is still this one. Once git has deleted it, another command
    /// can have its own there. For as long as it is there, no other command can create one.
    fn is_there(&self) -> bool {
        let found = File::open(&self.path).and_then(|found| file_number(&found));
        let own = file_number(&self.opened);
        matches!((found, own), (Ok(found), Ok(own)) if found == own)
    }
}

fn lock(folder: &Path) -> Result<Option<WorktreeLock>, Error> {
    let path = folder.join(POOL_LOCK);
    refuse_link(&path)?;
    WorktreeLock::try_acquire(&path).map_err(|error| failed("lock", path, error))
}

/// Makes sure that the folder for new worktrees is there, and returns its real path, which is
/// how git calls it.
fn create_folder(main_checkout: &Path, folder: Option<&WorktreeFolder>) -> Result<PathBuf, Error> {
    let folder = if let Some(folder) = folder {
        folder.from_main_checkout(main_checkout)
    } else {
        let folder = folder::open(main_checkout)?.join(WORKTREES);
        refuse_link(&folder)?;
        folder
    };
    let created = fs::create_dir_all(&folder).and_then(|()| folder.canonicalize());
    created.map_err(|error| failed("create", folder, error))
}
