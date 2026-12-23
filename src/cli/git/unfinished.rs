//! Finding out what in a worktree would be lost or in the way if another branch were checked out.

use std::fmt;
use std::path::Path;

use super::{Error, failure, git_folder, git_in};

/// Something that git has begun and that waits for a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::cli) enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Bisect,
}

impl Operation {
    /// What git keeps in its folder for the worktree for as long as it lasts. `sequencer` is
    /// there for a series of commits, also between two of them.
    const SIGNS: [(&str, Self); 7] = [
        ("MERGE_HEAD", Self::Merge),
        ("rebase-merge", Self::Rebase),
        ("rebase-apply", Self::Rebase),
        ("CHERRY_PICK_HEAD", Self::CherryPick),
        ("REVERT_HEAD", Self::Revert),
        ("sequencer", Self::CherryPick),
        ("BISECT_LOG", Self::Bisect),
    ];
}

impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::Bisect => "bisect",
        })
    }
}

/// What has not ended in the worktree with this root, if anything.
pub(in crate::cli) async fn operation(root: &Path) -> Result<Option<Operation>, Error> {
    let folder = git_folder(root, "--git-dir").await?;
    let is_there = |sign: &str| folder.join(sign).symlink_metadata().is_ok();
    let mut signs = Operation::SIGNS.into_iter();
    Ok(signs.find_map(|(sign, operation)| is_there(sign).then_some(operation)))
}

/// The path of a file that is changed, or that git neither tracks nor ignores, if there is one.
pub(in crate::cli) async fn first_change(root: &Path) -> Result<Option<String>, Error> {
    // Without the first option, git would write into its folder for a worktree that is only
    // looked at. The last two are there because a setting can hide such changes.
    let options = [
        "--porcelain",
        "-z",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ];
    let args = [&["--no-optional-locks", "status"][..], &options].concat();
    let output = git_in(root, &args).await?;
    if !output.status.success() {
        return Err(failure(&output));
    }
    // An entry is two letters, a space and the path.
    let first = output.stdout.split(|byte| *byte == 0).next();
    let path = first.and_then(|entry| entry.get(3..));
    Ok(path.map(|path| String::from_utf8_lossy(path).into_owned()))
}

/// Whether the worktree is at a commit that would be lost: no branch and no tag has it, and
/// neither has the history of `known`.
pub(in crate::cli) async fn has_commits_on_no_branch(
    root: &Path,
    known: &str,
) -> Result<bool, Error> {
    // Git can have deleted `known` since, when nothing led to it any more.
    let search = ["rev-list", "--ignore-missing", "--max-count=1", "HEAD"];
    let elsewhere = ["--not", known, "--branches", "--remotes", "--tags"];
    let output = git_in(root, &[&search[..], &elsewhere].concat()).await?;
    if output.status.success() {
        Ok(!output.stdout.is_empty())
    } else {
        Err(failure(&output))
    }
}
