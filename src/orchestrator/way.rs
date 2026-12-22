use std::io;
use std::path::{Component, Path, PathBuf};

/// Why nothing can be put at a path, and which part of the way to it is the reason.
#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", path.display())]
pub(crate) struct Blocked {
    pub(super) path: PathBuf,
    pub(super) source: io::Error,
}

/// Fails when the way from the worktree to `item` leads out of the worktree, or cannot be a way.
/// Folders may be missing on it.
pub(super) fn check(worktree: &Path, item: &Path) -> Result<(), Blocked> {
    let mut way = worktree.to_owned();
    let folders = item.parent().into_iter().flat_map(Path::components);
    for part in folders.filter(|part| *part != Component::CurDir) {
        way.push(part);
        let source = match way.symlink_metadata() {
            Ok(found) if found.is_dir() => continue,
            Ok(found) if found.is_symlink() => io::Error::other("it is a symbolic link"),
            Ok(_) => io::Error::other("it is not a folder"),
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => error,
        };
        return Err(Blocked { path: way, source });
    }
    Ok(())
}
