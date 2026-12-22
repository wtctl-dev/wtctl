//! The file in which a project lists the ignored files that a new worktree needs. Other tools
//! read it too.

use std::fs;
use std::io;
use std::path::Path;

use wtctl_config::Pattern;

use super::error::Error;
use super::git::{self, Branch};

pub(super) const NAME: &str = ".worktreeinclude";

/// Why the file is there and cannot be used.
#[derive(Debug, thiserror::Error)]
pub(super) enum Unreadable {
    #[error("on the base branch `{branch}`, {reason}")]
    OnBranch { branch: String, reason: String },
    #[error("it is a symbolic link; put the file itself there")]
    Link,
    #[error("cannot read it: {0}")]
    OnDisk(#[from] io::Error),
    #[error(transparent)]
    Git(#[from] Error),
}

/// Reads the patterns of the file, if it is there. `branch` is the one that the config in force
/// came from. Without one, the file is that of the worktree with this root.
pub(super) async fn read(
    root: &Path,
    branch: Option<&Branch>,
) -> Result<Option<Vec<Pattern>>, Unreadable> {
    let text = match branch {
        Some(branch) => on_branch(branch).await?,
        None => on_disk(root)?,
    };
    Ok(text.map(|text| Pattern::all_in(&text).collect()))
}

async fn on_branch(branch: &Branch) -> Result<Option<String>, Unreadable> {
    let mut texts = git::files(branch, &[NAME.to_owned()]).await?;
    let text = texts.remove(NAME).transpose();
    text.map_err(|reason| Unreadable::OnBranch {
        branch: branch.name.clone(),
        reason,
    })
}

fn on_disk(root: &Path) -> Result<Option<String>, Unreadable> {
    let file = root.join(NAME);
    match file.symlink_metadata() {
        Ok(found) if found.is_symlink() => Err(Unreadable::Link),
        Ok(_) => Ok(Some(fs::read_to_string(file)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}
