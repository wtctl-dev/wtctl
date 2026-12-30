//! Changing what is checked out, and creating worktrees.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Output;

use super::{Branch, Error, failure, git, git_in, git_in_while, line};

/// What `switch` checks out.
pub(in crate::cli) enum Checkout<'a> {
    /// A branch that the repository has.
    Existing(&'a str),
    /// A new branch.
    New { name: &'a str, start: &'a Branch },
    /// A new branch with the name of the one on `origin` that it starts from and tracks.
    Tracking { name: &'a str, start: &'a Branch },
}

/// Whether git accepts a text as the name of a branch.
pub(in crate::cli) async fn is_branch_name(name: &str) -> Result<bool, Error> {
    let output = git(&["check-ref-format", "--branch", name]).await?;
    // It also takes what stands for a branch, such as `@{-1}`, and prints the name of that one.
    Ok(output.status.success() && line(output)? == name)
}

/// Creates a worktree in `folder`, which is there and empty. It has no branch. When git fails
/// halfway, it deletes the folder. `is_there` tells whether it is still the same one, because git
/// must not be run again in that of another command.
pub(in crate::cli) async fn add_worktree(
    folder: &Path,
    commit: &str,
    is_there: impl Fn() -> bool,
) -> Result<(), Error> {
    let command = ["worktree", "add", "--quiet", "--detach", "--"].map(OsStr::new);
    let args = [&command[..], &[folder.as_os_str(), OsStr::new(commit)]].concat();
    succeeded(&git_in_while(Path::new("."), &args, is_there).await?)
}

/// Deletes the worktree in `folder`, with everything in it.
pub(in crate::cli) async fn remove_worktree(folder: &Path) -> Result<(), Error> {
    let command = ["worktree", "remove", "--force", "--"].map(OsStr::new);
    let args = [&command[..], &[folder.as_os_str()]].concat();
    run(Path::new("."), &args).await
}

/// Checks out a branch in the worktree with this root.
pub(in crate::cli) async fn switch(root: &Path, checkout: &Checkout<'_>) -> Result<(), Error> {
    match checkout {
        Checkout::Existing(name) => run(root, &["switch", "--quiet", "--no-guess", name]).await,
        Checkout::New { name, start } => {
            let args = ["switch", "--quiet", "--no-track", "-c", name, &start.commit];
            run(root, &args).await
        }
        Checkout::Tracking { name, start } => {
            // A branch of the repository can be called `origin/main` too.
            let start = format!("refs/remotes/{}", start.name);
            run(root, &["switch", "--quiet", "--track", "-c", name, &start]).await
        }
    }
}

/// Leaves the worktree at its commit, without a branch.
pub(in crate::cli) async fn let_go(root: &Path) -> Result<(), Error> {
    run(root, &["switch", "--quiet", "--detach"]).await
}

/// Deletes a branch of the repository, whatever is on it. Git refuses when a worktree has it.
pub(in crate::cli) async fn delete_branch(name: &str) -> Result<(), Error> {
    run(Path::new("."), &["branch", "--quiet", "-D", "--", name]).await
}

/// The commit that the worktree is at.
pub(in crate::cli) async fn head(root: &Path) -> Result<String, Error> {
    let output = git_in(root, &["rev-parse", "--verify", "HEAD^{commit}"]).await?;
    if output.status.success() {
        line(output)
    } else {
        Err(failure(&output))
    }
}

async fn run(folder: &Path, args: &[impl AsRef<OsStr>]) -> Result<(), Error> {
    succeeded(&git_in(folder, args).await?)
}

fn succeeded(output: &Output) -> Result<(), Error> {
    if output.status.success() {
        Ok(())
    } else {
        Err(failure(output))
    }
}
