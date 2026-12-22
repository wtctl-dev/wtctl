use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use wtctl_platform::{CopiedFile, copy_modified, create_private_folder, path_from_bytes};

use super::{NotCopied, copy_file_or_link, unless_gone};

/// How many files are copied at once.
const THREADS: usize = 4;

/// A folder that is being copied. Its folders are there from the start, and get their files
/// afterwards.
pub(super) struct Tree {
    /// Each comes after the one it is in.
    folders: Vec<Folder>,
    files: Vec<File>,
}

struct Folder {
    from: PathBuf,
    to: PathBuf,
    metadata: Metadata,
}

/// A file or a link.
struct File {
    /// The number of its folder.
    folder: usize,
    name: OsString,
}

impl Tree {
    /// Creates every folder. Nothing is returned when `from` is gone.
    pub(super) fn create(from: &Path, to: &Path) -> Result<Option<Self>, NotCopied> {
        let mut tree = Self {
            folders: Vec::new(),
            files: Vec::new(),
        };
        let mut waiting = vec![(from.to_owned(), to.to_owned())];
        while let Some((folder, to)) = waiting.pop() {
            if !belongs_elsewhere(&folder, from) {
                waiting.extend(tree.create_folder(&folder, &to)?);
            }
        }
        Ok((!tree.folders.is_empty()).then_some(tree))
    }

    /// Creates one folder, notes the files that belong into it, and returns the folders that
    /// do.
    fn create_folder(
        &mut self,
        from: &Path,
        to: &Path,
    ) -> Result<Vec<(PathBuf, PathBuf)>, NotCopied> {
        let failed = NotCopied::at(from);
        let Some(metadata) = unless_gone(from.symlink_metadata()).map_err(&failed)? else {
            return Ok(Vec::new());
        };
        let Some(entries) = unless_gone(fs::read_dir(from)).map_err(&failed)? else {
            return Ok(Vec::new());
        };
        create_private_folder(to).map_err(&failed)?;

        let mut inside = Vec::new();
        for entry in entries {
            let entry = entry.map_err(&failed)?;
            let Some(kind) = unless_gone(entry.file_type()).map_err(&failed)? else {
                continue;
            };
            let name = entry.file_name();
            if kind.is_dir() {
                inside.push((entry.path(), to.join(name)));
            } else if kind.is_file() || kind.is_symlink() {
                let folder = self.folders.len();
                self.files.push(File { folder, name });
            }
        }
        self.folders.push(Folder {
            from: from.to_owned(),
            to: to.to_owned(),
            metadata,
        });
        Ok(inside)
    }

    /// Copies every file, and says how the worst one was copied. There is nothing to say when
    /// none has content.
    pub(super) fn copy_files(&self) -> Result<Option<CopiedFile>, NotCopied> {
        let next = AtomicUsize::new(0);
        let work = || {
            let mut copied = None;
            while let Some(file) = self.files.get(next.fetch_add(1, Ordering::Relaxed)) {
                match self.copy_file(file) {
                    Ok(one) => copied = copied.max(one),
                    Err(error) => {
                        // The other threads find nothing more to do.
                        next.store(self.files.len(), Ordering::Relaxed);
                        return Err(error);
                    }
                }
            }
            Ok(copied)
        };
        thread::scope(|scope| {
            let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
            let mut copied = None;
            for thread in threads {
                let one = thread.join();
                copied = copied.max(one.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?);
            }
            Ok(copied)
        })
    }

    fn copy_file(&self, file: &File) -> Result<Option<CopiedFile>, NotCopied> {
        let folder = &self.folders[file.folder];
        let from = folder.from.join(&file.name);
        copy_file_or_link(&from, &folder.to.join(&file.name)).map_err(NotCopied::at(&from))
    }

    /// Gives the folders their own times and permissions, after which nothing can be added.
    pub(super) fn finish(self) -> Result<(), NotCopied> {
        // A change in a folder changes its time, so the innermost come first.
        for Folder { from, to, metadata } in self.folders.into_iter().rev() {
            copy_modified(&metadata, &to)
                .and_then(|()| fs::set_permissions(&to, metadata.permissions()))
                .map_err(NotCopied::at(&from))?;
        }
        Ok(())
    }
}

/// Whether the folder is another worktree or a submodule, and its repository is not copied with
/// `item`. A clone in `item` can have submodules, whose repositories are in that clone.
pub(super) fn belongs_elsewhere(folder: &Path, item: &Path) -> bool {
    let git = folder.join(".git");
    let is_file = git.symlink_metadata().is_ok_and(|found| found.is_file());
    is_file && !leads_into(&git, item).unwrap_or(false)
}

/// Whether the repository that a `.git` file names is in `item`, and also is for a copy of both.
fn leads_into(git: &Path, item: &Path) -> io::Result<bool> {
    let text = fs::read(git)?;
    let Some(path) = text.strip_prefix(b"gitdir: ") else {
        return Ok(false);
    };
    let path = path_from_bytes(path.trim_ascii_end());
    // The copy would go on using the original of an absolute path.
    if path.is_absolute() {
        return Ok(false);
    }
    let repository = git.with_file_name(path).canonicalize()?;
    Ok(repository.starts_with(item.canonicalize()?))
}
