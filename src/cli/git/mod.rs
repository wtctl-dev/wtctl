mod checkout;
mod selection;
mod unfinished;

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use tokio::time::{Instant, sleep};

use super::error::{Error, program_failure};
pub(super) use checkout::{
    Checkout, add_worktree, delete_branch, head, is_branch_name, let_go, remove_worktree, switch,
};
pub(super) use selection::Selection;
pub(super) use unfinished::{Operation, first_change, has_commits_on_no_branch, operation};

/// The base branch of a repository that says nothing about it.
pub(super) const USUAL_BRANCH: &str = "main";

const VARIABLES: [(&str, Option<&str>); 10] = [
    // Git tells some failures apart only in words.
    ("LC_ALL", Some("C")),
    // In a clone that does not hold every file, git would get a missing one from
    // the remote.
    ("GIT_NO_LAZY_FETCH", Some("1")),
    // How git reads a path is up to the arguments. The first three do not go together with
    // `--literal-pathspecs`, and `check-ignore` refuses to run with the last one.
    ("GIT_GLOB_PATHSPECS", None),
    ("GIT_NOGLOB_PATHSPECS", None),
    ("GIT_ICASE_PATHSPECS", None),
    ("GIT_LITERAL_PATHSPECS", None),
    // Git sets these for its hooks, and they would take the place of the
    // current folder.
    ("GIT_DIR", None),
    ("GIT_WORK_TREE", None),
    ("GIT_COMMON_DIR", None),
    // It is the index of one worktree, and git is asked about another one too.
    ("GIT_INDEX_FILE", None),
];

/// What git says when a worktree is added or removed while it reads its entries, or adds one.
///
/// `could not open` is not here. `git worktree prune` can take a new entry for a stale one, and git
/// can have deleted the folder of the new worktree before it says so. Another command can have a
/// worktree of its own there by the next try.
const CHANGE_SIGNS: [&str; 4] = [
    "failed to read",
    "Invalid path",
    "could not create directory of",
    "could not create leading directories of",
];
/// The status that git exits with after a line that starts with `fatal: `.
const GAVE_UP: i32 = 128;
/// How long to wait for such a change to end. It takes only a moment, but an entry that a crash has
/// left half written stays like that.
const CHANGE_LIMIT: Duration = Duration::from_secs(1);
const CHANGE_PAUSE: Duration = Duration::from_millis(20);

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
    } else if says(&output, "not a git repository: ")
        // Since git 2.56.
        || says(&output, "gitfile does not point to a valid repository: ")
    {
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

/// The branch that is checked out in the worktree with this root, if one is.
pub(super) async fn branch(root: &Path) -> Result<Option<String>, Error> {
    // Without `--short`, for the reason given in `default_branch`.
    let reference = answer_in(root, &["symbolic-ref", "--quiet", "HEAD"]).await?;
    Ok(reference.as_deref().and_then(branch_name))
}

/// The worktrees of the repository whose folders are there, each with its
/// branch. The folder of a bare repository is not one of them.
pub(super) async fn worktrees() -> Result<Vec<(PathBuf, Option<String>)>, Error> {
    let listed = listed_worktrees().await?.into_iter();
    let worktrees = listed.filter(Listed::is_there);
    Ok(worktrees.map(|w| (w.path, w.branch)).collect())
}

/// Where the checkout is that the repository was made with.
pub(super) enum MainCheckout {
    /// It is the worktree that was asked about.
    Here,
    Elsewhere(PathBuf),
    /// The repository has none, such as a bare one.
    Missing,
}

/// `root` is that of a worktree of the repository.
pub(super) async fn main_checkout(root: &Path) -> Result<MainCheckout, Error> {
    let own = git_folder(root, "--git-dir").await?.canonicalize();
    let common = git_folder(root, "--git-common-dir").await?.canonicalize();
    if let (Ok(own), Ok(common)) = (own, common)
        && own == common
    {
        return Ok(MainCheckout::Here);
    }
    // Git lists it first. In a submodule, that is the folder of the repository.
    let first = listed_worktrees().await?.into_iter().next();
    Ok(match first {
        Some(first) if !first.is_bare && is_repository(&first.path) => {
            MainCheckout::Elsewhere(first.path)
        }
        _ => MainCheckout::Missing,
    })
}

/// A folder in which git keeps the repository of a worktree, or what is only about the worktree.
async fn git_folder(root: &Path, option: &str) -> Result<PathBuf, Error> {
    let output = git_in(root, &["rev-parse", option]).await?;
    if !output.status.success() {
        return Err(failure(&output));
    }
    let path = output.stdout.strip_suffix(b"\n");
    let path = path.unwrap_or(&output.stdout);
    // Git can give it relative to the folder it was asked in.
    Ok(root.join(wtctl_platform::path_from_bytes(path)))
}

/// A worktree as git knows it.
pub(super) struct Listed {
    pub(super) path: PathBuf,
    pub(super) branch: Option<String>,
    /// It is the folder of a bare repository.
    is_bare: bool,
}

impl Listed {
    /// Whether it is a worktree whose folder is there. Git lists a deleted one until it is
    /// pruned, and in a submodule, it lists the folder of the repository as one. A folder that
    /// cannot be entered is still a worktree.
    pub(super) fn is_there(&self) -> bool {
        let is_worktree = match self.path.join(".git").symlink_metadata() {
            Ok(_) => true,
            Err(error) => !matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ),
        };
        !self.is_bare && is_worktree
    }
}

/// Everything that git lists as a worktree of the repository.
pub(super) async fn listed_worktrees() -> Result<Vec<Listed>, Error> {
    let output = git(&["worktree", "list", "--porcelain"]).await?;
    if !output.status.success() {
        return Err(failure(&output));
    }
    // Not as text, because one odd path would then hide all the others.
    let mut worktrees: Vec<Listed> = Vec::new();
    for line in output.stdout.split(|byte| *byte == b'\n') {
        if let Some(path) = line.strip_prefix(b"worktree ") {
            worktrees.push(Listed {
                path: wtctl_platform::path_from_bytes(path),
                branch: None,
                is_bare: false,
            });
        } else if let Some(last) = worktrees.last_mut() {
            if line == b"bare" {
                last.is_bare = true;
            } else if let Some(reference) = line.strip_prefix(b"branch ") {
                last.branch = branch_name(&String::from_utf8_lossy(reference));
            }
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

#[derive(Clone)]
pub(super) struct Branch {
    /// As git calls it, with `origin/` before the name of a branch there.
    pub(super) name: String,
    pub(super) commit: String,
}

/// Where a branch can be, as the part of its reference between `refs/` and its name.
const HERE: &str = "heads/";
const ON_A_REMOTE: &str = "remotes/";
const ON_ORIGIN: &str = "remotes/origin/";

/// The branch called `name`, in the repository or else on `origin`.
pub(super) async fn find_branch(name: &str) -> Result<Option<Branch>, Error> {
    Ok(branch_among(&references().await?, name, &[HERE, ON_ORIGIN]))
}

/// The branch that a person means who can also name that of a remote, such as `upstream/main`.
pub(super) async fn find_branch_anywhere(name: &str) -> Result<Option<Branch>, Error> {
    let places = [HERE, ON_A_REMOTE, ON_ORIGIN];
    Ok(branch_among(&references().await?, name, &places))
}

/// Whether `name` is that of a branch of a remote, with the remote in it.
pub(super) async fn is_on_a_remote(name: &str) -> Result<bool, Error> {
    Ok(branch_among(&references().await?, name, &[ON_A_REMOTE]).is_some())
}

/// Whether there is a branch called `name`, in the repository or on `origin`.
/// In a repository without commits, its current branch counts.
pub(super) async fn branch_exists(name: &str) -> Result<bool, Error> {
    let references = references().await?;
    if references.is_empty() && name != "HEAD" {
        let current = answer(&["symbolic-ref", "--quiet", "--short", "HEAD"]).await?;
        return Ok(current.as_deref() == Some(name));
    }
    Ok(branch_among(&references, name, &[HERE, ON_ORIGIN]).is_some())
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

fn branch_among(references: &[u8], name: &str, places: &[&str]) -> Option<Branch> {
    // `refs/remotes/origin/HEAD` exists, but only points at a branch.
    if name == "HEAD" || name.ends_with("/HEAD") {
        return None;
    }
    places.iter().find_map(|place| {
        let wanted = format!("refs/{place}{name}");
        let commit = references.split(|byte| *byte == b'\n').find_map(|line| {
            let commit = line.strip_suffix(wanted.as_bytes())?.strip_suffix(b" ")?;
            String::from_utf8(commit.to_vec()).ok()
        })?;
        let remote = place.strip_prefix(ON_A_REMOTE).unwrap_or_default();
        Some(Branch {
            name: format!("{remote}{name}"),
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

/// The files of the worktree with this root whose paths match the pattern, whether git tracks them,
/// ignores them or does neither. Their paths start at the root. It does not look into another
/// worktree or repository in there.
pub(super) async fn files_like(root: &Path, pattern: &str) -> Result<Vec<PathBuf>, Error> {
    let pattern = format!(":(glob){pattern}");
    let args = ["ls-files", "-z", "--cached", "--others", "--", &pattern];
    let output = git_in(root, &args).await?;
    if !output.status.success() {
        return Err(failure(&output));
    }
    let paths = output.stdout.split(|byte| *byte == 0);
    let paths = paths.filter(|path| !path.is_empty());
    Ok(paths.map(wtctl_platform::path_from_bytes).collect())
}

/// Whether git ignores a file. It does not ignore one that it tracks.
pub(super) async fn is_ignored(file: &Path) -> Result<bool, Error> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Ok(false);
    };
    // Git takes a name that starts with `:` for an instruction, but not a path that does not.
    let path = Path::new(".").join(name);
    let args = ["check-ignore", "--quiet", "--"].map(OsStr::new);
    // From elsewhere, git refuses a file in a submodule.
    let output = git_in(folder, &[args.as_slice(), &[path.as_os_str()]].concat()).await?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(failure(&output)),
    }
}

/// Asks git something that it answers with status 1 when there is no such
/// thing.
async fn answer(args: &[&str]) -> Result<Option<String>, Error> {
    answer_in(Path::new("."), args).await
}

async fn answer_in(folder: &Path, args: &[&str]) -> Result<Option<String>, Error> {
    let output = git_in(folder, args).await?;
    match output.status.code() {
        Some(0) => line(output).map(Some),
        Some(1) => Ok(None),
        _ => Err(failure(&output)),
    }
}

async fn git(args: &[&str]) -> Result<Output, Error> {
    git_in(Path::new("."), args).await
}

/// Runs git in another folder. Some of its commands read an entry of every worktree, and fail when
/// another program is adding or removing one. They have changed nothing by then, and work a moment
/// later. Only `worktree add` can also fail like this halfway.
async fn git_in(folder: &Path, args: &[impl AsRef<OsStr>]) -> Result<Output, Error> {
    git_in_while(folder, args, || true).await
}

/// Like `git_in`, but runs git another time only if `may_repeat` allows it.
async fn git_in_while(
    folder: &Path,
    args: &[impl AsRef<OsStr>],
    may_repeat: impl Fn() -> bool,
) -> Result<Output, Error> {
    let started = Instant::now();
    loop {
        let output = run_git(folder, args).await?;
        if !met_a_change(&output) || started.elapsed() >= CHANGE_LIMIT || !may_repeat() {
            return Ok(output);
        }
        sleep(CHANGE_PAUSE).await;
    }
}

/// Whether git has failed because another program was adding or removing a worktree.
fn met_a_change(output: &Output) -> bool {
    // A hook of the repository can print the same, and git has made changes before it runs one. But
    // only git itself is likely to exit with this status.
    if output.status.code() != Some(GAVE_UP) {
        return false;
    }
    let error = String::from_utf8_lossy(&output.stderr);
    let is_sign = |line: &str| {
        let words = line.strip_prefix("fatal: ");
        words.is_some_and(|words| CHANGE_SIGNS.iter().any(|sign| words.starts_with(sign)))
    };
    // With the last worktree, git also removes the folder that holds the entries.
    let is_entry = |line: &str| line.contains("/worktrees/") || line.contains("/worktrees'");
    error.lines().any(|line| is_sign(line) && is_entry(line))
}

async fn run_git(folder: &Path, args: &[impl AsRef<OsStr>]) -> Result<Output, Error> {
    let output = wtctl_exec::run_in(folder, "git", args, &VARIABLES);
    output.await.map_err(|error| {
        Error::GitFailed(if error.kind() == io::ErrorKind::NotFound {
            "git was not found; install it, or add its folder to the PATH".to_owned()
        } else {
            format!("cannot run `git`: {error}")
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
