use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process;

use crate::{Error, TEXT};

/// The folder of the skill among those of an agent. Other files in it are left alone.
#[derive(Debug)]
pub(crate) struct Folder {
    path: PathBuf,
    file: PathBuf,
}

/// What is in such a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    /// There is no skill.
    Nothing,
    /// The skill of this wtctl.
    Current,
    /// The skill of another version of wtctl, or one that somebody has edited.
    OutOfDate,
    /// Something that wtctl did not write.
    NotOurs,
}

/// The line in the front matter that says that wtctl wrote the file.
const MARK: &str = "generated-by: wtctl";

impl Folder {
    /// The folder of the skill in `skills`, where an agent looks for skills.
    pub(crate) fn new(skills: &Path) -> Self {
        let path = skills.join("wtctl");
        Self {
            file: path.join("SKILL.md"),
            path,
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    pub(crate) fn content(&self) -> Result<Content, Error> {
        // wtctl never makes a link, and through one it would change a file elsewhere.
        if self.path.is_symlink() || self.file.is_symlink() {
            return Ok(Content::NotOurs);
        }
        match fs::read(&self.file) {
            Ok(text) if text == TEXT.as_bytes() => Ok(Content::Current),
            Ok(text) if has_mark(&String::from_utf8_lossy(&text)) => Ok(Content::OutOfDate),
            Ok(_) => Ok(Content::NotOurs),
            // A file in the place of the folder.
            Err(_) if self.path.is_file() => Ok(Content::NotOurs),
            Err(error) if is_missing(&error) => Ok(Content::Nothing),
            Err(source) => Err(failed("read", &self.file)(source)),
        }
    }

    /// Writes the skill. An agent that reads it meanwhile gets the old text or the new one.
    pub(crate) fn write(&self) -> Result<(), Error> {
        fs::create_dir_all(&self.path).map_err(failed("create", &self.path))?;
        // Another wtctl may write the skill at the same time.
        let draft = self.path.join(format!(".SKILL.md.{}", process::id()));
        write_through(&draft)
            .and_then(|()| fs::rename(&draft, &self.file))
            .map_err(|source| {
                let _ = fs::remove_file(&draft);
                failed("write", &self.file)(source)
            })
    }

    /// Removes the skill, and the folder unless something else is in it.
    pub(crate) fn remove(&self) -> Result<(), Error> {
        fs::remove_file(&self.file).map_err(failed("remove", &self.file))?;
        match fs::remove_dir(&self.path) {
            Err(error) if error.kind() != ErrorKind::DirectoryNotEmpty => {
                Err(failed("remove", &self.path)(error))
            }
            Ok(()) | Err(_) => Ok(()),
        }
    }
}

/// Writes the skill to `path`, and returns once it is on disk.
fn write_through(path: &Path) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(TEXT.as_bytes())?;
    file.sync_all()
}

fn has_mark(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim);
    lines.next() == Some("---") && lines.take_while(|line| *line != "---").any(|l| l == MARK)
}

fn is_missing(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn failed(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Error {
    move |source| Error::Failed {
        action,
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use tempfile::TempDir;

    use super::*;

    /// What a test puts at `<skills>/wtctl`, and what has to be found there.
    type Case = (&'static str, fn(&Path), Content);

    const OLD: &str = "---\nname: wtctl\nmetadata:\n  generated-by: wtctl\n---\nold\n";
    const UNMARKED: &str = "---\nname: wtctl\n---\ngenerated-by: wtctl\n";

    fn put(folder: &Path, text: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("SKILL.md"), text).unwrap();
    }

    const CASES: [Case; 11] = [
        ("empty", |_| {}, Content::Nothing),
        ("current", |path| put(path, TEXT), Content::Current),
        ("out of date", |path| put(path, OLD), Content::OutOfDate),
        ("no mark", |path| put(path, UNMARKED), Content::NotOurs),
        (
            "only notes",
            |path| {
                fs::create_dir(path).unwrap();
                fs::write(path.join("notes.md"), "").unwrap();
            },
            Content::Nothing,
        ),
        (
            "a linked folder",
            |path| {
                let elsewhere = path.with_file_name("elsewhere");
                put(&elsewhere, OLD);
                symlink(elsewhere, path).unwrap();
            },
            Content::NotOurs,
        ),
        (
            "a folder linked to nowhere",
            |path| symlink("nowhere", path).unwrap(),
            Content::NotOurs,
        ),
        (
            "a linked file",
            |path| {
                let elsewhere = path.with_file_name("elsewhere");
                put(&elsewhere, OLD);
                fs::create_dir(path).unwrap();
                symlink(elsewhere.join("SKILL.md"), path.join("SKILL.md")).unwrap();
            },
            Content::NotOurs,
        ),
        (
            "a file linked to nowhere",
            |path| {
                fs::create_dir(path).unwrap();
                symlink("nowhere", path.join("SKILL.md")).unwrap();
            },
            Content::NotOurs,
        ),
        (
            "a file",
            |path| fs::write(path, "").unwrap(),
            Content::NotOurs,
        ),
        (
            "not text",
            |path| {
                fs::create_dir(path).unwrap();
                fs::write(path.join("SKILL.md"), [0xff, 0xfe]).unwrap();
            },
            Content::NotOurs,
        ),
    ];

    #[test]
    fn what_is_there_is_recognised() {
        for (name, prepare, expected) in CASES {
            let skills = TempDir::new().unwrap();
            let folder = Folder::new(skills.path());
            prepare(folder.path());
            assert_eq!(folder.content().unwrap(), expected, "{name}");
        }
    }

    #[test]
    fn a_skill_is_written_and_removed_beside_other_files() {
        let home = TempDir::new().unwrap();
        let folder = Folder::new(&home.path().join(".kiro/skills"));

        folder.write().unwrap();
        assert_eq!(folder.content().unwrap(), Content::Current);
        put(folder.path(), OLD);
        folder.write().unwrap();
        assert_eq!(fs::read_to_string(folder.file()).unwrap(), TEXT);
        // Nothing is left of the draft.
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);

        let notes = folder.path().join("notes.md");
        fs::write(&notes, "").unwrap();
        folder.remove().unwrap();
        assert_eq!(folder.content().unwrap(), Content::Nothing);
        assert!(notes.exists());

        folder.write().unwrap();
        fs::remove_file(&notes).unwrap();
        folder.remove().unwrap();
        assert!(!folder.path().exists());
    }

    #[test]
    fn a_failure_names_the_path_and_leaves_the_old_skill() {
        let skills = TempDir::new().unwrap();
        let folder = Folder::new(skills.path());
        put(folder.path(), OLD);
        fs::set_permissions(folder.path(), Permissions::from_mode(0o500)).unwrap();

        for failed in [folder.write(), folder.remove()] {
            let message = failed.unwrap_err().to_string();
            let path = folder.file().to_str().unwrap();
            assert!(message.contains(path), "{message}");
        }
        assert_eq!(fs::read_to_string(folder.file()).unwrap(), OLD);
        fs::set_permissions(folder.path(), Permissions::from_mode(0o700)).unwrap();
    }
}
