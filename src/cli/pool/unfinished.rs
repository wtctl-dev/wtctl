use std::fmt;
use std::path::Path;

use super::super::error::Error;
use super::super::git::{self, Operation};
use super::super::output;

/// Work in a worktree that the next session would lose or stumble over.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::cli) enum Unfinished {
    Operation(Operation),
    /// The path of a file that is changed, or that git neither tracks nor ignores.
    Changes(String),
    CommitsOnNoBranch,
}

impl Unfinished {
    /// `free_at` is the commit at which the worktree was last let go. What was there then is no
    /// unfinished work, also when its branch was deleted since.
    pub(super) async fn find(root: &Path, free_at: &str) -> Result<Option<Self>, Error> {
        // It comes first, because it says more than the changes that it brings with it.
        if let Some(operation) = git::operation(root).await? {
            return Ok(Some(Self::Operation(operation)));
        }
        if let Some(path) = git::first_change(root).await? {
            return Ok(Some(Self::Changes(path)));
        }
        let is_lost = git::branch(root).await?.is_none()
            && git::has_commits_on_no_branch(root, free_at).await?;
        Ok(is_lost.then_some(Self::CommitsOnNoBranch))
    }

    /// Tells what there is in the worktree with this root, and what comes of it.
    pub(in crate::cli) fn advice(&self, root: &Path) -> String {
        format!(
            "{} has unfinished work: {self}; it stays there, and `wtctl lease` does not hand the \
             worktree out until it is committed or removed",
            root.display()
        )
    }
}

impl fmt::Display for Unfinished {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Operation(operation) => write!(f, "a {operation} that has not ended"),
            Self::Changes(path) => {
                let path = output::in_one_line(path);
                write!(f, "uncommitted changes, such as `{path}`")
            }
            Self::CommitsOnNoBranch => f.write_str("commits that are on no branch"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const NOBODY: [(&str, Option<&str>); 5] = [
        ("GIT_CONFIG_GLOBAL", Some("/dev/null")),
        ("GIT_AUTHOR_NAME", Some("Test")),
        ("GIT_AUTHOR_EMAIL", Some("test@localhost")),
        ("GIT_COMMITTER_NAME", Some("Test")),
        ("GIT_COMMITTER_EMAIL", Some("test@localhost")),
    ];

    /// Runs git with each of these lines, and returns how the last one ended.
    async fn git(root: &Path, lines: &[&str]) -> bool {
        let mut is_success = true;
        for line in lines {
            let args: Vec<_> = line.split(' ').collect();
            let output = wtctl_exec::run_in(root, "git", &args, &NOBODY).await;
            is_success = output.unwrap().status.success();
        }
        is_success
    }

    /// A repository that ignores `cache`, with a commit on each of two branches that do not go
    /// together. It is on `main`.
    async fn repository() -> (tempfile::TempDir, String) {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert!(git(root, &["init --quiet -b main"]).await);
        fs::write(root.join(".gitignore"), "cache\n").unwrap();
        assert!(git(root, &["add .", "commit --quiet -m first", "branch other"]).await);
        for branch in ["other", "main"] {
            assert!(git(root, &[&format!("switch --quiet {branch}")]).await);
            fs::write(root.join("file"), branch).unwrap();
            assert!(git(root, &["add .", "commit --quiet -m second"]).await);
        }
        let free_at = super::git::head(root).await.unwrap();
        (folder, free_at)
    }

    #[tokio::test]
    async fn work_that_would_be_lost_or_in_the_way_is_unfinished() {
        let changes = |path: &str| Some(Unfinished::Changes(path.to_owned()));
        let operation = |operation| Some(Unfinished::Operation(operation));
        let nothing: &[&str] = &[];
        for (file, lines, expected) in [
            (None, nothing, None),
            (Some("cache"), nothing, None),
            (Some("file"), nothing, changes("file")),
            (Some("new file"), nothing, changes("new file")),
            (
                Some("new"),
                &["config status.showUntrackedFiles no"],
                changes("new"),
            ),
            (Some("new"), &["add .", "commit --quiet -m third"], None),
            (
                None,
                &[
                    "init --quiet lib",
                    "-C lib commit --quiet --allow-empty -m first",
                    "add lib",
                    "commit --quiet -m lib",
                    "config diff.ignoreSubmodules all",
                    "-C lib commit --quiet --allow-empty -m second",
                ],
                changes("lib"),
            ),
            (None, &["merge other"], operation(Operation::Merge)),
            (None, &["rebase other"], operation(Operation::Rebase)),
            (
                None,
                &["cherry-pick other"],
                operation(Operation::CherryPick),
            ),
            (
                None,
                &["switch --quiet --detach", "commit --allow-empty -m lost"],
                Some(Unfinished::CommitsOnNoBranch),
            ),
            (
                None,
                &[
                    "switch --quiet --detach",
                    "commit --allow-empty -m kept",
                    "tag kept",
                ],
                None,
            ),
            // The branch that it was let go from is gone.
            (
                None,
                &[
                    "switch --quiet --detach",
                    "branch -D main",
                    "commit --allow-empty -m lost",
                    "reset --quiet --hard HEAD~1",
                ],
                None,
            ),
        ] {
            let (folder, free_at) = repository().await;
            if let Some(file) = file {
                fs::write(folder.path().join(file), "mine").unwrap();
            }
            git(folder.path(), lines).await;
            let found = Unfinished::find(folder.path(), &free_at).await.unwrap();
            assert_eq!(found, expected, "{file:?} {lines:?}");
        }
    }
}
