//! Creates the folders of the hooks in a new project. The files in them belong to the project
//! from then on, so one that is there already is never changed.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use wtctl_model::WORKTREE_FOLDER;

use super::super::way::{self, Blocked};
use super::{HOOKS_FOLDER, Hook};

/// Git keeps no empty folder, so each one gets this file. It is no step.
const EXPLANATION: &str = "README.md";

/// Why the folder of a hook could not be created, and which file or folder is the reason.
#[derive(Debug)]
pub(crate) struct NotCreated {
    pub(crate) path: PathBuf,
    pub(crate) source: io::Error,
}

impl From<Blocked> for NotCreated {
    fn from(Blocked { path, source }: Blocked) -> Self {
        Self { path, source }
    }
}

/// Creates what is missing of the folders at the root of the worktree. It returns the path of
/// each, in the order in which the hooks run.
pub(crate) fn create_hook_folders(worktree: &Path) -> Result<Vec<PathBuf>, NotCreated> {
    let hooks = Hook::ALL.into_iter();
    hooks.map(|hook| hook.create_folder(worktree)).collect()
}

impl Hook {
    fn create_folder(self, worktree: &Path) -> Result<PathBuf, NotCreated> {
        let folder = Path::new(WORKTREE_FOLDER)
            .join(HOOKS_FOLDER)
            .join(self.as_str());
        way::check(worktree, &folder.join(EXPLANATION))?;

        let folder = worktree.join(folder);
        if let Err(source) = fs::create_dir_all(&folder) {
            let path = folder;
            return Err(NotCreated { path, source });
        }
        let path = folder.join(EXPLANATION);
        match create_file(&path, &self.explanation()) {
            Ok(()) => Ok(folder),
            Err(source) => Err(NotCreated { path, source }),
        }
    }

    fn explanation(self) -> String {
        let name = self.as_str();
        let moment = match self {
            Self::BeforeCreate => {
                "\
`wtctl attach` and `wtctl lease` run the steps in this folder before they create
the resources of a new environment, and again before a resource is created or
rebuilt. This is the place to write a file that a container needs. A variable
that needs a resource which is not there yet is not set."
            }
            Self::AfterCreate => {
                "\
`wtctl attach` and `wtctl lease` run the steps in this folder when a new
environment is ready, and again when a resource was created or rebuilt. This is
the place to migrate and seed a database."
            }
            Self::BeforeDestroy => {
                "\
`wtctl detach` runs the steps in this folder while everything is still there.
This is the place to remove what a step of `after-create` has made and wtctl
does not know, such as a storage bucket."
            }
            Self::AfterDestroy => {
                "\
`wtctl detach` runs the steps in this folder when the environment is gone. This
is the place to delete files that a container has left in the worktree."
            }
        };
        let variables = match self {
            Self::BeforeCreate | Self::AfterCreate | Self::BeforeDestroy => {
                "\
their names, with the variables that `wtctl exec` gives a program."
            }
            Self::AfterDestroy => {
                "\
their names. They get what `wtctl exec` tells a program about the worktree, such
as `WTCTL_WORKTREE`, but no variable of the app."
            }
        };
        let failure = match self {
            Self::BeforeCreate | Self::AfterCreate => {
                "\
When one fails, the next `wtctl attach`
starts again from the first."
            }
            Self::BeforeDestroy => {
                "\
When one fails, nothing is
removed, and the next `wtctl detach` starts again from the first."
            }
            Self::AfterDestroy => {
                "\
When one fails, there is only
a warning, because the environment is gone."
            }
        };
        format!(
            "\
# {name}

{moment}

A step is a file whose name starts with two digits and a hyphen, such as
`10-migrate.sh`, and it has to be executable. The steps run in the order of
{variables} A name that
starts with a digit in any other way is a mistake. wtctl ignores other files,
such as this one.

Each step has to be safe to run twice. {failure}

`wtctl validate` lists the steps and finds mistakes.
"
        )
    }
}

/// Creates the file, unless there is something at `path`, such as a link.
fn create_file(path: &Path, text: &str) -> io::Result<()> {
    let mut file = match File::create_new(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        Err(error) => return Err(error),
    };
    let written = file
        .write_all(text.as_bytes())
        // Some file systems report a full disk only now.
        .and_then(|()| file.sync_all());
    if written.is_err() {
        // The next attempt would keep a part of the file.
        let _ = fs::remove_file(path);
    }
    written
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::super::super::testing::read;
    use super::super::FoundHooks;
    use super::*;

    #[test]
    fn a_new_folder_has_no_step_and_no_mistake() {
        let worktree = tempfile::tempdir().unwrap();
        let folders = create_hook_folders(worktree.path()).unwrap();
        for folder in folders {
            assert!(folder.join(EXPLANATION).is_file(), "{}", folder.display());
        }

        let config = "project: w8n3r6ty\nnamespaces: {root: {path: .}}";
        let found = FoundHooks::find(worktree.path(), &read(config.to_owned()));
        assert_eq!(found.steps().count(), 0);
        assert_eq!(found.mistakes, []);
    }

    #[test]
    fn only_what_is_missing_is_created() {
        let worktree = tempfile::tempdir().unwrap();
        let hooks = worktree.path().join(".wtctl/hooks");
        let mine = ["after-create/10-migrate.sh", "after-create/README.md"];
        fs::create_dir_all(hooks.join("after-create")).unwrap();
        for file in mine {
            fs::write(hooks.join(file), "mine").unwrap();
        }

        create_hook_folders(worktree.path()).unwrap();

        for file in mine {
            assert_eq!(fs::read_to_string(hooks.join(file)).unwrap(), "mine");
        }
        for hook in ["before-create", "before-destroy", "after-destroy"] {
            assert!(hooks.join(hook).join("README.md").is_file(), "{hook}");
        }
    }

    #[test]
    fn a_file_or_a_link_in_the_way_is_named() {
        for name in [".wtctl", ".wtctl/hooks", ".wtctl/hooks/after-create"] {
            let worktree = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            let path = worktree.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();

            fs::write(&path, "mine").unwrap();
            let error = create_hook_folders(worktree.path()).unwrap_err();
            assert_eq!(error.path, path);
            assert_eq!(fs::read_to_string(&path).unwrap(), "mine");

            fs::remove_file(&path).unwrap();
            symlink(outside.path(), &path).unwrap();
            let error = create_hook_folders(worktree.path()).unwrap_err();
            assert_eq!(error.path, path);
            assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0, "{name}");
        }
    }
}
