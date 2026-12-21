use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Output;

use super::error::{Error, program_failure};

/// The base branch of a repository that says nothing about it.
pub(super) const USUAL_BRANCH: &str = "main";

const VARIABLES: [(&str, Option<&str>); 8] = [
    // Git tells some failures apart only in words.
    ("LC_ALL", Some("C")),
    // In a clone that does not hold every file, git would get a missing one from
    // the remote.
    ("GIT_NO_LAZY_FETCH", Some("1")),
    // They do not go together with `--literal-pathspecs`.
    ("GIT_GLOB_PATHSPECS", None),
    ("GIT_NOGLOB_PATHSPECS", None),
    ("GIT_ICASE_PATHSPECS", None),
    // Git sets these for its hooks, and they would take the place of the
    // current folder.
    ("GIT_DIR", None),
    ("GIT_WORK_TREE", None),
    ("GIT_COMMON_DIR", None),
];

/// Where the current folder is.
enum Place {
    Worktree(PathBuf),
    NoWorktree,
    /// A linked worktree whose repository was deleted. Git tells why it is no
    /// longer a worktree.
    LostRepository(Error),
}

/// The root of the worktree that holds the current folder.
pub(super) async fn root() -> Result<PathBuf, Error> {
    match place().await? {
        Place::Worktree(root) => Ok(root),
        Place::NoWorktree => Err(Error::NotInWorktree),
        // The user has to see the path that git names.
        Place::LostRepository(error) => Err(error),
    }
}

/// The root of the worktree that holds the current folder, if one does.
pub(super) async fn root_if_any() -> Result<Option<PathBuf>, Error> {
    match place().await? {
        Place::Worktree(root) => Ok(Some(root)),
        Place::NoWorktree | Place::LostRepository(_) => Ok(None),
    }
}

async fn place() -> Result<Place, Error> {
    let output = git(&["rev-parse", "--show-toplevel"]).await?;
    Ok(if output.status.success() {
        Place::Worktree(line(output).map(PathBuf::from)?)
    } else if says(&output, "not a git repository (or any")
        || says(&output, "must be run in a work tree")
    {
        Place::NoWorktree
    } else if says(&output, "not a git repository: ") {
        Place::LostRepository(failure(&output))
    } else {
        return Err(failure(&output));
    })
}

/// Whether `folder` is the root of a repository, of a submodule or of a
/// worktree. In the last two, `.git` is a file.
pub(super) fn is_repository(folder: &Path) -> bool {
    folder.join(".git").exists()
}

/// The branch that is checked out, if one is.
pub(super) async fn branch() -> Result<Option<String>, Error> {
    // Without `--short`, for the reason given in `default_branch`.
    let reference = answer(&["symbolic-ref", "--quiet", "HEAD"]).await?;
    Ok(reference.as_deref().and_then(branch_name))
}

/// The worktrees of the repository whose folders are there, each with its
/// branch. The folder of a bare repository is not one of them.
pub(super) async fn worktrees() -> Result<Vec<(PathBuf, Option<String>)>, Error> {
    let mut listed = listed_worktrees().await?;
    // Git lists a deleted worktree until it is pruned, and in a submodule, it
    // lists the folder of the repository as one. A folder that cannot be entered
    // is still a worktree.
    listed.retain(|(path, _)| match path.join(".git").symlink_metadata() {
        Ok(_) => true,
        Err(error) => !matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ),
    });
    Ok(listed)
}

/// The worktrees of the repository as git knows them, each with its branch.
async fn listed_worktrees() -> Result<Vec<(PathBuf, Option<String>)>, Error> {
    let output = git(&["worktree", "list", "--porcelain"]).await?;
    if !output.status.success() {
        return Err(failure(&output));
    }
    // Not as text, because one odd path would then hide all the others.
    let mut worktrees = Vec::new();
    for line in output.stdout.split(|byte| *byte == b'\n') {
        if let Some(path) = line.strip_prefix(b"worktree ") {
            worktrees.push((wtctl_platform::path_from_bytes(path), None));
        } else if line == b"bare" {
            worktrees.pop();
        } else if let Some(reference) = line.strip_prefix(b"branch ")
            && let Some((_, branch)) = worktrees.last_mut()
        {
            *branch = branch_name(&String::from_utf8_lossy(reference));
        }
    }
    Ok(worktrees)
}

fn branch_name(reference: &str) -> Option<String> {
    reference.strip_prefix("refs/heads/").map(str::to_owned)
}

/// The default branch of `origin`, if git knows it.
pub(super) async fn default_branch() -> Result<Option<String>, Error> {
    // Without `--short`, which gives a longer name when a branch of the
    // repository is called `origin/main` too.
    let reference = answer(&["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]).await?;
    Ok(reference.and_then(|r| r.strip_prefix("refs/remotes/origin/").map(str::to_owned)))
}

pub(super) struct Branch {
    /// As git calls it, with `origin/` before the name of a branch there.
    pub(super) name: String,
    commit: String,
}

/// The branch called `name`, in the repository or else on `origin`.
pub(super) async fn find_branch(name: &str) -> Result<Option<Branch>, Error> {
    Ok(branch_among(&references().await?, name))
}

/// Whether there is a branch called `name`, in the repository or on `origin`.
/// In a repository without commits, its current branch counts.
pub(super) async fn branch_exists(name: &str) -> Result<bool, Error> {
    let references = references().await?;
    if references.is_empty() && name != "HEAD" {
        let current = answer(&["symbolic-ref", "--quiet", "--short", "HEAD"]).await?;
        return Ok(current.as_deref() == Some(name));
    }
    Ok(branch_among(&references, name).is_some())
}

/// Every reference after the object it leads to, one on each line.
async fn references() -> Result<Vec<u8>, Error> {
    // Asked about one name, git would look for a file, and find `main` for
    // `Main` where the file system ignores case.
    let output = git(&["for-each-ref", "--format=%(objectname) %(refname)"]).await?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(failure(&output))
    }
}

fn branch_among(references: &[u8], name: &str) -> Option<Branch> {
    // `refs/remotes/origin/HEAD` exists, but only points at a branch.
    if name == "HEAD" {
        return None;
    }
    ["", "origin/"].into_iter().find_map(|place| {
        let folder = if place.is_empty() { "heads" } else { "remotes" };
        let wanted = format!("refs/{folder}/{place}{name}");
        let commit = references.split(|byte| *byte == b'\n').find_map(|line| {
            let commit = line.strip_suffix(wanted.as_bytes())?.strip_suffix(b" ")?;
            String::from_utf8(commit.to_vec()).ok()
        })?;
        Some(Branch {
            name: format!("{place}{name}"),
            commit,
        })
    })
}

/// The text of some files by their paths, or why one cannot be read.
pub(super) type Texts = HashMap<String, Result<String, String>>;

/// Reads files as they are on a branch. Their paths start at the root of the
/// repository. A file that is not there is left out.
pub(super) async fn files(branch: &Branch, paths: &[String]) -> Result<Texts, Error> {
    // No path holds a NUL, and no program can be given one.
    let paths: Vec<_> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| !path.contains('\0'))
        .collect();
    let mut texts = Texts::new();
    // Without a path, git would list everything.
    if paths.is_empty() {
        return Ok(texts);
    }
    let list = ["--literal-pathspecs", "ls-tree", "-z", "--full-tree", "--"];
    let Branch { name, commit } = branch;
    let output = git(&[&list[..], &[commit], &paths].concat()).await?;
    if !output.status.success() {
        let fetch = format!("git ls-tree -r {name}");
        return Err(unreadable(name, &output, &fetch));
    }
    // Each entry is `<mode> <type> <object>`, a tab and the path.
    for entry in String::from_utf8_lossy(&output.stdout).split('\0') {
        let Some((about, path)) = entry.split_once('\t') else {
            continue;
        };
        let about: Vec<_> = about.split(' ').collect();
        let text = match about[..] {
            // Git has the path that the link leads to, and not what is there.
            ["120000", ..] => Err("it is a symbolic link; commit the file itself".to_owned()),
            [_, "blob", object] => {
                let output = git(&["cat-file", "blob", object]).await?;
                if !output.status.success() {
                    let file = format!("{name}:{path}");
                    return Err(unreadable(&file, &output, &format!("git show {file}")));
                }
                String::from_utf8(output.stdout)
                    .map_err(|_| "cannot read it: it is not valid UTF-8".to_owned())
            }
            _ => Err("it is not a file".to_owned()),
        };
        texts.insert(path.to_owned(), text);
    }
    Ok(texts)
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

/// `what` could not be read. Most likely, the clone does not hold it, and
/// `fetch` is the command that gets it.
fn unreadable(what: &str, output: &Output, fetch: &str) -> Error {
    Error::GitFailed(format!(
        "cannot read {what}: {}; if this clone was made with `--filter`, run `{fetch}` to fetch \
         what is missing",
        failure(output)
    ))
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
