use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use wtctl_model::WORKTREE_FOLDER as FOLDER;

use super::super::error::Error;
use super::super::folder::{self, POOL_MARK, failed, read_numbered, refuse_link};

/// Says that a worktree belongs to the pool.
pub(super) struct Mark {
    /// The commit at which the worktree was last let go.
    pub(super) free_at: String,
}

/// What is in the file.
#[derive(Serialize, Deserialize)]
struct Content {
    /// The number of the very file this is written in. A copy of the worktree has another one,
    /// and does not belong to the pool.
    inode: u64,
    free_at: String,
}

impl Mark {
    /// The mark of the worktree with this root, if it has one of its own.
    pub(super) fn read(root: &Path) -> Result<Option<Self>, Error> {
        let folder = root.join(FOLDER);
        let path = folder.join(POOL_MARK);
        refuse_link(&folder)?;
        refuse_link(&path)?;
        let (text, number) = match read_numbered(&path) {
            Ok(read) => read,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(failed("read", path, error)),
        };
        let content = serde_json::from_slice::<Content>(&text).ok();
        let own = content.filter(|content| content.inode == number);
        Ok(own.map(|Content { free_at, .. }| Self { free_at }))
    }

    /// Puts the mark in the place of the one that is there. Only one command may do so at a
    /// time.
    pub(super) fn write(&self, root: &Path) -> Result<(), Error> {
        let folder = folder::open(root)?;
        let path = folder.join(POOL_MARK);
        self.put(&folder.join(format!("{POOL_MARK}.new")), &path)
            .map_err(|error| failed("write", path, error))
    }

    fn put(&self, draft: &Path, path: &Path) -> io::Result<()> {
        // An attempt that was cut short can have left it there.
        wtctl_platform::remove_all(draft)?;
        let mut file = File::create_new(draft)?;
        let content = Content {
            inode: wtctl_platform::file_number(&file)?,
            free_at: self.free_at.clone(),
        };
        file.write_all(&serde_json::to_vec(&content)?)?;
        // Some file systems report a full disk only now.
        file.sync_all()?;
        fs::rename(draft, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_does_not_belong_to_the_pool() {
        let [root, copy] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        assert!(Mark::read(root.path()).unwrap().is_none());

        for free_at in ["a", "b"] {
            let mark = Mark {
                free_at: free_at.to_owned(),
            };
            mark.write(root.path()).unwrap();
            let mark = Mark::read(root.path()).unwrap().unwrap();
            assert_eq!(mark.free_at, free_at);
        }

        let folder = folder::open(copy.path()).unwrap();
        let original = root.path().join(FOLDER).join(POOL_MARK);
        fs::copy(original, folder.join(POOL_MARK)).unwrap();
        assert!(Mark::read(copy.path()).unwrap().is_none());
    }
}
