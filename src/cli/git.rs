use std::io;
use std::path::{Path, PathBuf};
use std::process::Output;

use super::error::{Error, program_failure};

const VARIABLES: [(&str, Option<&str>); 4] = [
    // Git tells some failures apart only in words.
    ("LC_ALL", Some("C")),
    // Git sets these for its hooks, and they would take the place of the
    // current folder.
    ("GIT_DIR", None),
    ("GIT_WORK_TREE", None),
    ("GIT_COMMON_DIR", None),
];

/// The root of the worktree that holds the current folder.
pub(super) async fn root() -> Result<PathBuf, Error> {
    // In a worktree that has lost its repository, git says `not a git
    // repository: ` and a path. That is another failure, and the user has to
    // see the path.
    let output = git(&["rev-parse", "--show-toplevel"]).await?;
    if output.status.success() {
        line(output).map(PathBuf::from)
    } else if says(&output, "not a git repository (or any")
        || says(&output, "must be run in a work tree")
    {
        Err(Error::NotInWorktree)
    } else {
        Err(failure(&output))
    }
}

/// The default branch of `origin`, if git knows it.
pub(super) async fn default_branch() -> Result<Option<String>, Error> {
    // Without `--short`, which gives a longer name when a branch of the
    // repository is called `origin/main` too.
    let reference = answer(&["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]).await?;
    Ok(reference.and_then(|r| r.strip_prefix("refs/remotes/origin/").map(str::to_owned)))
}

/// Whether there is a branch called `name`, in the repository or on `origin`.
/// In a repository without commits, its current branch counts.
pub(super) async fn branch_exists(name: &str) -> Result<bool, Error> {
    // `refs/remotes/origin/HEAD` exists, but only points at a branch.
    if name == "HEAD" {
        return Ok(false);
    }
    // Asked about one name, git would look for a file, and find `main` for
    // `Main` where the file system ignores case.
    let output = git(&["for-each-ref", "--format=%(refname)"]).await?;
    if !output.status.success() {
        return Err(failure(&output));
    }
    let references = output.stdout;
    if references.is_empty() {
        let current = answer(&["symbolic-ref", "--quiet", "--short", "HEAD"]).await?;
        return Ok(current.as_deref() == Some(name));
    }
    let wanted = ["refs/heads/", "refs/remotes/origin/"].map(|prefix| format!("{prefix}{name}"));
    Ok(references
        .split(|byte| *byte == b'\n')
        .any(|reference| wanted.iter().any(|w| w.as_bytes() == reference)))
}

/// Asks git something that it answers with status 1 when there is no such
/// thing.
async fn answer(args: &[&str]) -> Result<Option<String>, Error> {
    let output = git(args).await?;
    match output.status.code() {
        Some(0) => line(output).map(Some),
        Some(1) => Ok(None),
        _ => Err(failure(&output)),
    }
}

async fn git(args: &[&str]) -> Result<Output, Error> {
    wtctl_exec::run_in(Path::new("."), "git", args, &VARIABLES)
        .await
        .map_err(|e| {
            Error::GitFailed(if e.kind() == io::ErrorKind::NotFound {
                "git was not found; install it, or add its folder to the PATH".to_owned()
            } else {
                format!("cannot run `git`: {e}")
            })
        })
}

fn line(output: Output) -> Result<String, Error> {
    let mut text = String::from_utf8(output.stdout).map_err(|e| {
        Error::GitFailed(format!(
            "`git` gave a name that is not valid UTF-8: {}",
            String::from_utf8_lossy(e.as_bytes()).trim_end()
        ))
    })?;
    if text.ends_with('\n') {
        text.pop();
    }
    Ok(text)
}

fn says(output: &Output, words: &str) -> bool {
    String::from_utf8_lossy(&output.stderr).contains(words)
}

fn failure(output: &Output) -> Error {
    let error = String::from_utf8_lossy(&output.stderr);
    Error::GitFailed(program_failure("git", output.status, &error))
}
