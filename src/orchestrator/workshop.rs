use std::io;
use std::path::{Path, PathBuf};

use wtctl_model::WORKTREE_FOLDER;
use wtctl_platform::{create_private_folder, remove_all};

/// A folder for what is not complete yet, on the file system of the worktree. Git ignores
/// it.
pub(crate) struct Workshop {
    pub(super) worktree: PathBuf,
    folder: PathBuf,
}

impl Workshop {
    /// Removes what an earlier run has left there.
    pub(crate) fn open(worktree: &Path) -> io::Result<Self> {
        let folder = Self::folder(worktree);
        remove_all(&folder)?;
        create_private_folder(&folder)?;
        Ok(Self {
            worktree: worktree.to_owned(),
            folder,
        })
    }

    /// Where it is, whether or not it is there.
    pub(super) fn folder(worktree: &Path) -> PathBuf {
        worktree.join(WORKTREE_FOLDER).join("copies")
    }

    /// Where something with this name can be made.
    pub(crate) fn place(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        // The next run tries it again.
        let _ = remove_all(&self.folder);
    }
}
