use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wtctl_model::{Id, LOCAL_FOLDER, WORKTREE_FOLDER};

use super::error::Error;

const FILE: &str = "environment.json";
/// It makes git ignore the folder, this file included.
const IGNORE: &str = ".gitignore";

/// The file that says that a worktree belongs to the pool.
pub(super) const POOL_MARK: &str = "pool.json";
/// The file whose lock a command holds while it hands out the worktree.
pub(super) const POOL_LOCK: &str = "pool.lock";
/// The file of the main checkout whose lock a command holds while it counts the worktrees of the
/// pool and adds one.
pub(super) const GROWTH_LOCK: &str = "pool-growth.lock";
/// The folder of the main checkout in which worktrees are created.
pub(super) const WORKTREES: &str = "worktrees";

/// What belongs to the pool, and not to the environment.
const OF_THE_POOL: [&str; 4] = [POOL_MARK, POOL_LOCK, GROWTH_LOCK, WORKTREES];

#[derive(Serialize, Deserialize)]
struct Content {
    id: String,
    /// The number of the very file this is written in. Moving a worktree keeps
    /// the number, but a copy of the file has another one.
    inode: u64,
    /// The file that the worktree uses as its config, if one was chosen. In the
    /// worktree, the path starts at its root, so that the worktree can be moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    config: Option<PathBuf>,
}

/// What the folder says about its worktree. Whether it is still true, only the
/// server knows.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Claim {
    NoEnvironment,
    /// The folder was copied from another worktree.
    Copied,
    Environment {
        id: String,
        config: Option<PathBuf>,
    },
}

impl Claim {
    /// The config that was chosen for the worktree.
    pub(super) fn config(&self) -> Option<&Path> {
        match self {
            Self::Environment { config, .. } => config.as_deref(),
            Self::NoEnvironment | Self::Copied => None,
        }
    }
}

pub(super) fn read(root: &Path) -> Result<Claim, Error> {
    let path = locate(root)?.join(FILE);
    refuse_link(&path)?;
    let (text, number) = match read_numbered(&path) {
        Ok(read) => read,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Claim::NoEnvironment),
        Err(error) => return Err(failed("read", path, error)),
    };
    Ok(match serde_json::from_slice::<Content>(&text) {
        Ok(content) if Id::parse(&content.id).is_none() => Claim::NoEnvironment,
        Ok(content) if content.inode != number => Claim::Copied,
        Ok(content) => Claim::Environment {
            id: content.id,
            config: content.config.map(|path| root.join(path)),
        },
        Err(_) => Claim::NoEnvironment,
    })
}

/// Whether both paths lead to the same folder.
pub(super) fn is_same(path: &Path, other: &Path) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    real(path) == real(other)
}

/// The path of the folder, whether or not it is there. Neither it nor the one around it is a link.
pub(super) fn locate(root: &Path) -> Result<PathBuf, Error> {
    refuse_link(&root.join(WORKTREE_FOLDER))?;
    let folder = root.join(LOCAL_FOLDER);
    refuse_link(&folder)?;
    Ok(folder)
}

/// A repository can hold links, and can come from anybody. Through one, wtctl
/// would work on files outside the worktree.
pub(super) fn refuse_link(path: &Path) -> Result<(), Error> {
    match path.symlink_metadata() {
        Ok(found) if found.is_symlink() => {
            let reason = io::Error::other("it is a symbolic link; delete it");
            Err(failed("use", path.to_owned(), reason))
        }
        // Whatever else is wrong shows when the path is used.
        _ => Ok(()),
    }
}

/// Reads a file that holds its own number, and returns it with the number it has.
pub(super) fn read_numbered(path: &Path) -> io::Result<(Vec<u8>, u64)> {
    let mut file = File::open(path)?;
    let mut text = Vec::new();
    file.read_to_end(&mut text)?;
    Ok((text, wtctl_platform::file_number(&file)?))
}

/// Makes sure that the folder is there and that git ignores it, and returns its path.
pub(super) fn open(root: &Path) -> Result<PathBuf, Error> {
    let folder = Folder::create(root)?;
    match new_attempt().and_then(|attempt| ignore(&folder.path, &attempt)) {
        Ok(()) => Ok(folder.path),
        Err(error) => {
            folder.take_back();
            Err(failed("write to", folder.path, error))
        }
    }
}

/// The folder, and what this command has created of it.
struct Folder {
    path: PathBuf,
    is_new: bool,
    /// The one around it, in which the project can have files.
    outer: PathBuf,
    is_new_outer: bool,
}

impl Folder {
    /// Creates what is missing.
    fn create(root: &Path) -> Result<Self, Error> {
        let path = locate(root)?;
        let outer = root.join(WORKTREE_FOLDER);
        let is_new_outer = create_if_missing(&outer)?;
        match create_if_missing(&path) {
            Ok(is_new) => Ok(Self {
                path,
                is_new,
                outer,
                is_new_outer,
            }),
            Err(error) => {
                if is_new_outer {
                    remove_empty(&outer);
                }
                Err(error)
            }
        }
    }

    /// Removes what this command has created, unless another one has put something in it since.
    fn take_back(&self) {
        if self.is_new {
            remove_unused(&self.path);
        }
        if self.is_new_outer {
            remove_empty(&self.outer);
        }
    }
}

/// Returns whether the folder was missing.
fn create_if_missing(folder: &Path) -> Result<bool, Error> {
    match fs::create_dir(folder) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(failed("create", folder.to_owned(), error)),
    }
}

/// Removes the folder, if it is there. What belongs to the pool stays, and git goes on ignoring
/// it. What belongs to the project stays too.
pub(super) fn remove(root: &Path) -> Result<(), Error> {
    let folder = locate(root)?;
    remove_all_but_the_pool(&folder).map_err(|error| failed("remove", folder, error))?;
    remove_empty(&root.join(WORKTREE_FOLDER));
    Ok(())
}

/// Removes the folder around that of wtctl, unless something is in it. It does not look first,
/// so a file that the project gets in the meantime is safe.
fn remove_empty(outer: &Path) {
    let _ = fs::remove_dir(outer);
}

fn remove_all_but_the_pool(folder: &Path) -> io::Result<()> {
    let is_folder = folder.symlink_metadata().is_ok_and(|found| found.is_dir());
    let has_pool = OF_THE_POOL
        .iter()
        .any(|name| folder.join(name).symlink_metadata().is_ok());
    if !is_folder || !has_pool {
        // An interrupted copy can have left folders in it that are not writable.
        return wtctl_platform::remove_all(folder);
    }
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let mut kept = OF_THE_POOL.iter().chain([&IGNORE, &FILE]);
        if !kept.any(|kept| name == *kept) {
            wtctl_platform::remove_all(&entry.path())?;
        }
    }
    // Without it, the worktree can be handed out.
    wtctl_platform::remove_all(&folder.join(FILE))
}

/// The file that will name the environment of a worktree. Until it is
/// finished, it has another name, so that nobody reads half of it.
pub(super) struct Draft {
    root: PathBuf,
    folder: Folder,
    file: File,
    path: PathBuf,
    attempt: String,
}

impl Draft {
    pub(super) fn create(root: &Path) -> Result<Self, Error> {
        let folder = Folder::create(root)?;
        let start = || {
            let attempt = new_attempt()?;
            ignore(&folder.path, &attempt)?;
            let path = folder.path.join(format!("{FILE}.{attempt}"));
            Ok((File::create_new(&path)?, path, attempt))
        };
        match start() {
            Ok((file, path, attempt)) => Ok(Self {
                root: root.to_owned(),
                folder,
                file,
                path,
                attempt,
            }),
            Err(error) => {
                folder.take_back();
                Err(failed("write to", folder.path, error))
            }
        }
    }

    /// Tells this attempt to attach a worktree from every other.
    pub(super) fn attempt(&self) -> &str {
        &self.attempt
    }

    /// `config` is the path of the file that the worktree is to use.
    pub(super) fn finish(mut self, environment: &str, config: Option<&Path>) -> Result<(), Error> {
        self.write(environment, config).map_err(|error| {
            self.discard();
            failed("write", self.folder.path.join(FILE), error)
        })
    }

    fn write(&mut self, environment: &str, config: Option<&Path>) -> io::Result<()> {
        let from_root = |path: &Path| path.strip_prefix(&self.root).unwrap_or(path).to_owned();
        let content = Content {
            id: environment.to_owned(),
            inode: wtctl_platform::file_number(&self.file)?,
            config: config.map(from_root),
        };
        self.file.write_all(&serde_json::to_vec(&content)?)?;
        // Some file systems report a full disk only now.
        self.file.sync_all()?;
        fs::rename(&self.path, self.folder.path.join(FILE))
    }

    /// Leaves the worktree as it was.
    pub(super) fn discard(&self) {
        let _ = fs::remove_file(&self.path);
        self.folder.take_back();
    }
}

/// A name that no other command uses.
fn new_attempt() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

/// Makes git ignore the folder. The file is renamed into place, because that
/// replaces a link, where writing to it would change the file it leads to.
fn ignore(folder: &Path, attempt: &str) -> io::Result<()> {
    let path = folder.join(format!("{IGNORE}.{attempt}"));
    let written = File::create_new(&path)
        .and_then(|mut file| file.write_all(b"*\n"))
        .and_then(|()| fs::rename(&path, folder.join(IGNORE)));
    if written.is_err() {
        let _ = fs::remove_file(&path);
    }
    written
}

/// Removes the folder, unless another command has put something in it since.
fn remove_unused(folder: &Path) {
    let is_unused = fs::read_dir(folder).is_ok_and(|mut entries| {
        entries.all(|entry| entry.is_ok_and(|entry| entry.file_name() == IGNORE))
    });
    if is_unused {
        let _ = fs::remove_file(folder.join(IGNORE));
        let _ = fs::remove_dir(folder);
    }
}

pub(super) fn failed(action: &'static str, path: PathBuf, source: io::Error) -> Error {
    Error::EnvironmentFileFailed {
        action,
        path,
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    const ID: &str = "k7m2x9qd";

    fn attached() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let draft = Draft::create(root.path()).unwrap();
        draft.finish(ID, None).unwrap();
        root
    }

    fn environment(config: Option<PathBuf>) -> Claim {
        Claim::Environment {
            id: ID.to_owned(),
            config,
        }
    }

    #[test]
    fn a_folder_names_the_environment_it_was_written_for() {
        let root = attached();
        let claim = read(root.path()).unwrap();
        assert_eq!(claim, environment(None));

        let names = fs::read_dir(root.path().join(LOCAL_FOLDER)).unwrap();
        assert_eq!(names.count(), 2, "the draft is still there");
    }

    #[test]
    fn a_chosen_config_is_kept_when_the_worktree_is_moved() {
        let parent = tempfile::tempdir().unwrap();
        let [old, new] = ["old", "new"].map(|name| parent.path().join(name));
        fs::create_dir(&old).unwrap();
        let outside = parent.path().join("other.yaml");
        for (file, after_the_move) in [
            (old.join("apps/a.yaml"), new.join("apps/a.yaml")),
            (outside.clone(), outside),
        ] {
            let draft = Draft::create(&old).unwrap();
            draft.finish(ID, Some(&file)).unwrap();
            assert_eq!(read(&old).unwrap(), environment(Some(file)));

            fs::rename(&old, &new).unwrap();
            assert_eq!(read(&new).unwrap(), environment(Some(after_the_move)));
            fs::rename(&new, &old).unwrap();
        }
    }

    #[test]
    fn a_copied_folder_is_told_from_the_original() {
        let root = attached();
        let copy = tempfile::tempdir().unwrap();
        fs::create_dir_all(copy.path().join(LOCAL_FOLDER)).unwrap();
        let [from, to] = [&root, &copy].map(|r| r.path().join(LOCAL_FOLDER).join(FILE));
        fs::copy(from, to).unwrap();

        assert_eq!(read(copy.path()).unwrap(), Claim::Copied);
    }

    #[test]
    fn a_failed_attempt_leaves_that_of_another_command_alone() {
        let root = tempfile::tempdir().unwrap();
        let first = Draft::create(root.path()).unwrap();
        let second = Draft::create(root.path()).unwrap();

        first.discard();
        second.finish(ID, None).unwrap();
        let claim = read(root.path()).unwrap();
        assert_eq!(claim, environment(None));
        assert!(root.path().join(LOCAL_FOLDER).join(IGNORE).exists());

        remove(root.path()).unwrap();
        Draft::create(root.path()).unwrap().discard();
        assert!(!root.path().join(WORKTREE_FOLDER).exists());
    }

    #[test]
    fn what_an_interrupted_copy_has_left_does_not_keep_the_folder() {
        let root = attached();
        let closed = root.path().join(LOCAL_FOLDER).join("copies/0");
        fs::create_dir_all(&closed).unwrap();
        fs::write(closed.join("file"), "").unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o555)).unwrap();

        remove(root.path()).unwrap();
        assert!(!root.path().join(WORKTREE_FOLDER).exists());
    }

    #[test]
    fn what_belongs_to_the_pool_stays() {
        let names = |root: &Path| {
            let entries = fs::read_dir(root.join(LOCAL_FOLDER)).unwrap();
            let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.collect();
            names.sort();
            names
        };
        for kept in OF_THE_POOL {
            let root = attached();
            let folder = root.path().join(LOCAL_FOLDER);
            fs::create_dir_all(folder.join("copies/0")).unwrap();
            fs::create_dir(folder.join(kept)).unwrap();
            fs::write(folder.join(kept).join("file"), "mine").unwrap();

            remove(root.path()).unwrap();
            assert_eq!(names(root.path()), [IGNORE, kept]);
            assert!(folder.join(kept).join("file").exists());
            assert_eq!(read(root.path()).unwrap(), Claim::NoEnvironment);

            // An attempt that fails takes nothing of it back.
            Draft::create(root.path()).unwrap().discard();
            assert_eq!(names(root.path()), [IGNORE, kept]);
        }
    }

    #[test]
    fn what_belongs_to_the_project_stays() {
        let root = tempfile::tempdir().unwrap();
        let outer = root.path().join(WORKTREE_FOLDER);
        // Only the project decides what git ignores there.
        let files = ["hooks/README.md", ".gitignore"].map(|name| outer.join(name));
        fs::create_dir_all(outer.join("hooks")).unwrap();
        for file in &files {
            fs::write(file, "mine").unwrap();
        }
        let assert_only_they_are_left = || {
            assert!(!root.path().join(LOCAL_FOLDER).exists());
            for file in &files {
                assert_eq!(fs::read_to_string(file).unwrap(), "mine");
            }
        };

        let draft = Draft::create(root.path()).unwrap();
        draft.finish(ID, None).unwrap();
        remove(root.path()).unwrap();
        assert_only_they_are_left();

        Draft::create(root.path()).unwrap().discard();
        assert_only_they_are_left();
    }

    #[test]
    fn nothing_is_written_through_a_link() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let mine = outside.path().join("mine");
        fs::write(&mine, "mine").unwrap();
        let folder = root.path().join(LOCAL_FOLDER);

        fs::create_dir_all(&folder).unwrap();
        symlink(&mine, folder.join(IGNORE)).unwrap();
        let draft = Draft::create(root.path()).unwrap();
        draft.finish(ID, None).unwrap();
        assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
        assert_eq!(fs::read_to_string(folder.join(IGNORE)).unwrap(), "*\n");

        fs::remove_file(folder.join(FILE)).unwrap();
        symlink(&mine, folder.join(FILE)).unwrap();
        assert!(read(root.path()).is_err());

        for linked in [LOCAL_FOLDER, WORKTREE_FOLDER] {
            let linked = root.path().join(linked);
            fs::remove_dir_all(&linked).unwrap();
            symlink(outside.path(), &linked).unwrap();
            assert!(read(root.path()).is_err());
            assert!(Draft::create(root.path()).is_err());
            assert!(remove(root.path()).is_err());
            assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
            fs::remove_file(&linked).unwrap();
            fs::create_dir(&linked).unwrap();
        }
    }

    #[test]
    fn a_missing_or_damaged_file_names_no_environment() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(read(root.path()).unwrap(), Claim::NoEnvironment);

        fs::create_dir_all(root.path().join(LOCAL_FOLDER)).unwrap();
        for text in ["", "{\"id\":", "{\"id\":\"../../x\",\"inode\":1}"] {
            fs::write(root.path().join(LOCAL_FOLDER).join(FILE), text).unwrap();
            assert_eq!(read(root.path()).unwrap(), Claim::NoEnvironment, "{text}");
        }
    }
}
