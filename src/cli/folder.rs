use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wtctl_model::Id;

use super::error::Error;

/// What wtctl keeps in a worktree is in this folder at its root.
const FOLDER: &str = ".wtctl";
const FILE: &str = "environment.json";
/// It makes git ignore the folder, this file included.
const IGNORE: &str = ".gitignore";

#[derive(Serialize, Deserialize)]
struct Content {
    id: String,
    /// The number of the very file this is written in. Moving a worktree keeps
    /// the number, but a copy of the file has another one.
    inode: u64,
}

/// What the folder says about its worktree. Whether it is still true, only the
/// server knows.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Claim {
    NoEnvironment,
    /// The folder was copied from another worktree.
    Copied,
    Environment(String),
}

pub(super) fn read(root: &Path) -> Result<Claim, Error> {
    let folder = root.join(FOLDER);
    let path = folder.join(FILE);
    refuse_link(&folder)?;
    refuse_link(&path)?;
    let (text, number) = match read_numbered(&path) {
        Ok(read) => read,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Claim::NoEnvironment),
        Err(error) => return Err(failed("read", path, error)),
    };
    Ok(match serde_json::from_slice::<Content>(&text) {
        Ok(content) if Id::parse(&content.id).is_none() => Claim::NoEnvironment,
        Ok(content) if content.inode != number => Claim::Copied,
        Ok(content) => Claim::Environment(content.id),
        Err(_) => Claim::NoEnvironment,
    })
}

/// A repository can hold links, and can come from anybody. Through one, wtctl
/// would work on files outside the worktree.
fn refuse_link(path: &Path) -> Result<(), Error> {
    match path.symlink_metadata() {
        Ok(found) if found.is_symlink() => {
            let reason = io::Error::other("it is a symbolic link; delete it");
            Err(failed("use", path.to_owned(), reason))
        }
        // Whatever else is wrong shows when the path is used.
        _ => Ok(()),
    }
}

fn read_numbered(path: &Path) -> io::Result<(Vec<u8>, u64)> {
    let mut file = File::open(path)?;
    let mut text = Vec::new();
    file.read_to_end(&mut text)?;
    Ok((text, wtctl_platform::file_number(&file)?))
}

/// Removes the folder, if it is there.
pub(super) fn remove(root: &Path) -> Result<(), Error> {
    let folder = root.join(FOLDER);
    match fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(failed("remove", folder, error))
        }
        _ => Ok(()),
    }
}

/// The file that will name the environment of a worktree. Until it is
/// finished, it has another name, so that nobody reads half of it.
pub(super) struct Draft {
    folder: PathBuf,
    /// The folder was not there before.
    is_new_folder: bool,
    file: File,
    path: PathBuf,
    attempt: String,
}

impl Draft {
    pub(super) fn create(root: &Path) -> Result<Self, Error> {
        let folder = root.join(FOLDER);
        refuse_link(&folder)?;
        let is_new_folder = match fs::create_dir(&folder) {
            Ok(()) => true,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => false,
            Err(error) => return Err(failed("create", folder, error)),
        };
        let start = || {
            let mut bytes = [0; 16];
            getrandom::fill(&mut bytes)?;
            let attempt = format!("{:032x}", u128::from_le_bytes(bytes));
            ignore(&folder, &attempt)?;
            let path = folder.join(format!("{FILE}.{attempt}"));
            Ok((File::create_new(&path)?, path, attempt))
        };
        match start() {
            Ok((file, path, attempt)) => Ok(Self {
                folder,
                is_new_folder,
                file,
                path,
                attempt,
            }),
            Err(error) => {
                if is_new_folder {
                    remove_unused(&folder);
                }
                Err(failed("write to", folder, error))
            }
        }
    }

    /// Tells this attempt to attach a worktree from every other.
    pub(super) fn attempt(&self) -> &str {
        &self.attempt
    }

    pub(super) fn finish(mut self, environment: &str) -> Result<(), Error> {
        self.write(environment).map_err(|error| {
            self.discard();
            failed("write", self.folder.join(FILE), error)
        })
    }

    fn write(&mut self, environment: &str) -> io::Result<()> {
        let content = Content {
            id: environment.to_owned(),
            inode: wtctl_platform::file_number(&self.file)?,
        };
        self.file.write_all(&serde_json::to_vec(&content)?)?;
        // Some file systems report a full disk only now.
        self.file.sync_all()?;
        fs::rename(&self.path, self.folder.join(FILE))
    }

    /// Leaves the worktree as it was.
    pub(super) fn discard(&self) {
        let _ = fs::remove_file(&self.path);
        if self.is_new_folder {
            remove_unused(&self.folder);
        }
    }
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

fn failed(action: &'static str, path: PathBuf, source: io::Error) -> Error {
    Error::EnvironmentFileFailed {
        action,
        path,
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    const ID: &str = "k7m2x9qd";

    fn attached() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        Draft::create(root.path()).unwrap().finish(ID).unwrap();
        root
    }

    #[test]
    fn a_folder_names_the_environment_it_was_written_for() {
        let root = attached();
        let claim = read(root.path()).unwrap();
        assert_eq!(claim, Claim::Environment(ID.to_owned()));

        let names = fs::read_dir(root.path().join(FOLDER)).unwrap();
        assert_eq!(names.count(), 2, "the draft is still there");
    }

    #[test]
    fn a_copied_folder_is_told_from_the_original() {
        let root = attached();
        let copy = tempfile::tempdir().unwrap();
        fs::create_dir(copy.path().join(FOLDER)).unwrap();
        let [from, to] = [&root, &copy].map(|r| r.path().join(FOLDER).join(FILE));
        fs::copy(from, to).unwrap();

        assert_eq!(read(copy.path()).unwrap(), Claim::Copied);
    }

    #[test]
    fn a_failed_attempt_leaves_that_of_another_command_alone() {
        let root = tempfile::tempdir().unwrap();
        let first = Draft::create(root.path()).unwrap();
        let second = Draft::create(root.path()).unwrap();

        first.discard();
        second.finish(ID).unwrap();
        let claim = read(root.path()).unwrap();
        assert_eq!(claim, Claim::Environment(ID.to_owned()));
        assert!(root.path().join(FOLDER).join(IGNORE).exists());

        remove(root.path()).unwrap();
        Draft::create(root.path()).unwrap().discard();
        assert!(!root.path().join(FOLDER).exists());
    }

    #[test]
    fn nothing_is_written_through_a_link() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let mine = outside.path().join("mine");
        fs::write(&mine, "mine").unwrap();
        let folder = root.path().join(FOLDER);

        fs::create_dir(&folder).unwrap();
        symlink(&mine, folder.join(IGNORE)).unwrap();
        Draft::create(root.path()).unwrap().finish(ID).unwrap();
        assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
        assert_eq!(fs::read_to_string(folder.join(IGNORE)).unwrap(), "*\n");

        fs::remove_file(folder.join(FILE)).unwrap();
        symlink(&mine, folder.join(FILE)).unwrap();
        assert!(read(root.path()).is_err());

        fs::remove_dir_all(&folder).unwrap();
        symlink(outside.path(), &folder).unwrap();
        assert!(read(root.path()).is_err());
        assert!(Draft::create(root.path()).is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_missing_or_damaged_file_names_no_environment() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(read(root.path()).unwrap(), Claim::NoEnvironment);

        fs::create_dir(root.path().join(FOLDER)).unwrap();
        for text in ["", "{\"id\":", "{\"id\":\"../../x\",\"inode\":1}"] {
            fs::write(root.path().join(FOLDER).join(FILE), text).unwrap();
            assert_eq!(read(root.path()).unwrap(), Claim::NoEnvironment, "{text}");
        }
    }
}
