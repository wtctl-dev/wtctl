//! Finds the hooks that a worktree has, and decides which of them are due. In a new project, it
//! creates their folders.
//!
//! It runs none. A folder is listed and its names are compared, because opened by its name,
//! `After-Create` would be a hook only where the file system ignores case.

mod create;

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use wtctl_config::Config;
use wtctl_model::{ResourceName, WORKTREE_FOLDER};

pub(crate) use create::{NotCreated, create_hook_folders};

/// The folder that holds those of the hooks, in `WORKTREE_FOLDER`.
const HOOKS_FOLDER: &str = "hooks";

/// A moment at which wtctl runs scripts of the project. They are in the order in which they
/// come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Hook {
    BeforeCreate,
    AfterCreate,
}

impl Hook {
    pub(crate) const ALL: [Self; 2] = [Self::BeforeCreate, Self::AfterCreate];

    /// The name of its folder.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::BeforeCreate => "before-create",
            Self::AfterCreate => "after-create",
        }
    }

    fn named(name: &OsStr) -> Option<Self> {
        Self::ALL.into_iter().find(|hook| name == hook.as_str())
    }

    /// The names of all of them, for a message.
    fn list() -> String {
        Self::ALL
            .map(|hook| format!("`{}`", hook.as_str()))
            .join(" and ")
    }
}

/// One file of a hook.
#[derive(Debug)]
pub(crate) struct Step {
    pub(crate) hook: Hook,
    /// It starts at the root of the worktree.
    pub(crate) path: PathBuf,
}

/// The hooks of a namespace. There is at least one step.
#[derive(Debug)]
pub(crate) struct NamespaceHooks {
    pub(crate) namespace: String,
    /// The folder of the namespace, as an absolute path.
    pub(crate) folder: PathBuf,
    /// Those of one hook are in the order in which they run.
    steps: Vec<Step>,
}

/// Something in a folder of hooks that would make a step silently not run.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Mistake {
    /// It is absolute.
    pub(crate) path: PathBuf,
    pub(crate) message: String,
}

/// What a worktree has of hooks.
#[derive(Debug, Default)]
pub(crate) struct FoundHooks {
    /// They are in the order in which they run: the root namespace comes first.
    pub(crate) namespaces: Vec<NamespaceHooks>,
    /// With one of these, no step may run.
    pub(crate) mistakes: Vec<Mistake>,
}

impl NamespaceHooks {
    pub(crate) fn steps(&self, hook: Hook) -> impl Iterator<Item = &Step> {
        self.steps.iter().filter(move |step| step.hook == hook)
    }

    /// Whether the create hooks have to run. `finished` are the namespaces whose create hooks
    /// have succeeded, and `new` are the resources that these did not know of.
    pub(crate) fn are_due(&self, finished: &[String], new: &BTreeSet<ResourceName>) -> bool {
        !finished.contains(&self.namespace)
            || new.iter().any(|name| name.namespace == self.namespace)
    }
}

impl FoundHooks {
    /// Looks into the folder of each namespace of the config. A branch need not have it.
    pub(crate) fn find(worktree: &Path, config: &Config) -> Self {
        let mut namespaces: Vec<_> = config.namespaces.iter().collect();
        // The others stay sorted by name.
        namespaces.sort_by_key(|(_, namespace)| namespace.path != ".");
        let mut found = Self::default();
        for (name, namespace) in namespaces {
            let mut search = Search {
                worktree,
                steps: Vec::new(),
                mistakes: &mut found.mistakes,
            };
            // Without the `.` that stands for the root.
            let folder: PathBuf = worktree.join(&namespace.path).components().collect();
            search.look_into(&folder);
            let steps = search.steps;
            if !steps.is_empty() {
                found.namespaces.push(NamespaceHooks {
                    namespace: name.clone(),
                    folder,
                    steps,
                });
            }
        }
        found
    }

    /// Every step with its namespace, in the order in which they run.
    pub(crate) fn steps(&self) -> impl Iterator<Item = (&str, &Step)> {
        steps_of(&self.namespaces)
    }
}

/// Every step of these namespaces, in the order in which they run.
pub(crate) fn steps_of(namespaces: &[NamespaceHooks]) -> impl Iterator<Item = (&str, &Step)> {
    Hook::ALL.into_iter().flat_map(move |hook| {
        namespaces.iter().flat_map(move |hooks| {
            let steps = hooks.steps(hook);
            steps.map(|step| (hooks.namespace.as_str(), step))
        })
    })
}

/// What the name of a file in the folder of a hook says about it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Meaning {
    Step,
    /// Somebody most likely meant it to be a step.
    WrongNumber,
    /// Such as a helper, or the backup of an editor, which can be executable.
    Nothing,
}

impl Meaning {
    fn of(name: &OsStr) -> Self {
        match name.as_encoded_bytes() {
            [.., b'~'] => Self::Nothing,
            [b'0'..=b'9', b'0'..=b'9', b'-', ..] => Self::Step,
            [b'0'..=b'9', ..] => Self::WrongNumber,
            _ => Self::Nothing,
        }
    }
}

/// The search for the hooks of one namespace.
struct Search<'a> {
    worktree: &'a Path,
    steps: Vec<Step>,
    mistakes: &'a mut Vec<Mistake>,
}

impl Search<'_> {
    /// `namespace` is the folder of the namespace.
    fn look_into(&mut self, namespace: &Path) {
        let mut hooks = namespace.to_owned();
        for name in [WORKTREE_FOLDER, HOOKS_FOLDER] {
            if !self.names(&hooks).iter().any(|found| found == name) {
                return;
            }
            hooks.push(name);
            if name == WORKTREE_FOLDER && hooks.is_symlink() {
                let message = "it is a symbolic link; put the folder itself here".to_owned();
                self.mistake(&hooks, message);
                return;
            }
        }
        if !self.require_folder(&hooks) {
            return;
        }
        for name in self.names(&hooks) {
            let path = hooks.join(&name);
            if Meaning::of(&name) != Meaning::Nothing {
                self.mistake(
                    &path,
                    format!(
                        "it would never run, because it is in no hook; put it into the folder of \
                         one: {}",
                        Hook::list()
                    ),
                );
            }
            match Hook::named(&name) {
                Some(hook) if self.require_folder(&path) => self.look_into_hook(hook, &path),
                None if path.is_dir() => self.look_into_other(&name, &path),
                Some(_) | None => {}
            }
        }
    }

    /// Whether it is a folder. It is a mistake when it is not, because no step in it could run.
    fn require_folder(&mut self, path: &Path) -> bool {
        let is_folder = path.is_dir();
        if !is_folder {
            let message = "it has to be a folder, which holds the steps".to_owned();
            self.mistake(path, message);
        }
        is_folder
    }

    fn look_into_hook(&mut self, hook: Hook, folder: &Path) {
        for name in self.names(folder) {
            let path = folder.join(&name);
            match Meaning::of(&name) {
                Meaning::Step => {
                    if let Err(message) = check_file(&path) {
                        self.mistake(&path, message);
                    }
                    let path = path.strip_prefix(self.worktree).unwrap_or(&path).to_owned();
                    self.steps.push(Step { hook, path });
                }
                Meaning::WrongNumber => self.mistake(
                    &path,
                    "the name of a step starts with two digits and a hyphen, as in \
                     `05-migrate.sh`; rename it"
                        .to_owned(),
                ),
                Meaning::Nothing => {}
            }
        }
    }

    /// A folder that is no hook can hold helpers, but no steps.
    fn look_into_other(&mut self, folder_name: &OsStr, folder: &Path) {
        for name in self.names(folder) {
            if Meaning::of(&name) != Meaning::Nothing {
                self.mistake(
                    &folder.join(&name),
                    format!(
                        "it would never run, because there is no hook `{}`; the hooks are {}",
                        folder_name.display(),
                        Hook::list()
                    ),
                );
            }
        }
    }

    /// The names in a folder, sorted by their bytes. There are none when it is not there.
    fn names(&mut self, folder: &Path) -> Vec<OsString> {
        let names = fs::read_dir(folder).and_then(|entries| {
            let names = entries.map(|entry| Ok(entry?.file_name()));
            names.collect::<io::Result<Vec<_>>>()
        });
        match names {
            Ok(mut names) => {
                names.sort();
                names
            }
            Err(error) => {
                if !matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) {
                    self.mistake(folder, format!("cannot read the folder: {error}"));
                }
                Vec::new()
            }
        }
    }

    fn mistake(&mut self, path: &Path, message: String) {
        let path = path.to_owned();
        self.mistakes.push(Mistake { path, message });
    }
}

/// Says why the file cannot be a step. A link counts as what it leads to.
fn check_file(path: &Path) -> Result<(), String> {
    match path.metadata() {
        Ok(file) if !file.is_file() => Err("a step has to be a file".to_owned()),
        Ok(file) if !wtctl_platform::is_executable(&file) => {
            Err("it is not executable; run `chmod +x` on it, and commit that".to_owned())
        }
        Ok(_) => Ok(()),
        Err(error) => Err(format!("cannot find out whether it is executable: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use tempfile::TempDir;

    use super::super::testing::read;
    use super::*;

    const NONE: [&str; 0] = [];

    fn write(worktree: &TempDir, path: &str, mode: u32) {
        let path = worktree.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
    }

    fn find(worktree: &TempDir) -> FoundHooks {
        let config = "project: w8n3r6ty\nnamespaces: {api: {path: apps/api}, web: {path: web}, \
                      zoo: {path: .}}";
        FoundHooks::find(worktree.path(), &read(config.to_owned()))
    }

    fn steps(found: &FoundHooks) -> Vec<String> {
        let steps = found.steps();
        steps
            .map(|(namespace, step)| format!("{namespace} {}", step.path.display()))
            .collect()
    }

    #[test]
    fn steps_come_by_hook_then_by_namespace_then_by_name() {
        let worktree = tempfile::tempdir().unwrap();
        for path in [
            ".wtctl/hooks/after-create/20-seed.sh",
            ".wtctl/hooks/after-create/10-migrate.sh",
            ".wtctl/hooks/after-create/15-Roles",
            ".wtctl/hooks/after-create/15-a",
            "apps/api/.wtctl/hooks/before-create/10-api.sh",
            "apps/api/.wtctl/hooks/after-create/10-api.sh",
        ] {
            write(&worktree, path, 0o755);
        }
        let found = find(&worktree);
        assert_eq!(found.mistakes, []);
        assert_eq!(
            steps(&found),
            [
                "api apps/api/.wtctl/hooks/before-create/10-api.sh",
                "zoo .wtctl/hooks/after-create/10-migrate.sh",
                "zoo .wtctl/hooks/after-create/15-Roles",
                "zoo .wtctl/hooks/after-create/15-a",
                "zoo .wtctl/hooks/after-create/20-seed.sh",
                "api apps/api/.wtctl/hooks/after-create/10-api.sh",
            ]
        );
        assert_eq!(found.namespaces[0].folder, worktree.path());
    }

    #[test]
    fn a_file_is_a_step_a_mistake_or_nothing() {
        for (path, mode, message) in [
            ("after-create/lib.sh", 0o644, None),
            ("after-create/README.md", 0o644, None),
            ("after-create/10-migrate.sh~", 0o755, None),
            ("after-create/5-migrate.sh~", 0o755, None),
            ("lib/common.sh", 0o644, None),
            ("lib.sh", 0o755, None),
            ("after-create/10-migrate.sh", 0o644, Some("`chmod +x`")),
            ("after-create/10-folder/file", 0o755, Some("be a file")),
            ("after-create/5-migrate.sh", 0o755, Some("two digits")),
            ("after-create/100-migrate.sh", 0o755, Some("two digits")),
            ("after-create/10_migrate.sh", 0o755, Some("a hyphen")),
            ("after-created/10-a.sh", 0o755, Some("`after-created`")),
            ("After-Create/10-a.sh", 0o755, Some("`After-Create`")),
            ("after-created/5-a.sh", 0o644, Some("`after-create`")),
            ("before-destroy/10-a.sh", 0o755, Some("`before-destroy`")),
            ("10-migrate.sh", 0o755, Some("in no hook")),
            ("after-create", 0o755, Some("be a folder")),
        ] {
            let worktree = tempfile::tempdir().unwrap();
            write(&worktree, &format!("web/.wtctl/hooks/{path}"), mode);
            let mistakes = find(&worktree).mistakes;
            let messages: Vec<_> = mistakes.iter().map(|m| m.message.as_str()).collect();
            match (messages.as_slice(), message) {
                ([], None) => assert_eq!(steps(&find(&worktree)), NONE, "{path}"),
                ([found], Some(words)) => assert!(found.contains(words), "{path}: {found}"),
                _ => panic!("{path}: {messages:?}"),
            }
        }
    }

    #[test]
    fn a_link_counts_as_what_it_leads_to() {
        let worktree = tempfile::tempdir().unwrap();
        write(&worktree, "scripts/run", 0o755);
        write(&worktree, "scripts/text", 0o644);
        let hook = worktree.path().join(".wtctl/hooks/after-create");
        fs::create_dir_all(&hook).unwrap();
        for (name, to) in [("10-a", "run"), ("20-b", "text"), ("30-c", "gone")] {
            symlink(worktree.path().join("scripts").join(to), hook.join(name)).unwrap();
        }
        let mistakes = find(&worktree).mistakes.into_iter();
        let mistakes: Vec<_> = mistakes.map(|mistake| mistake.path).collect();
        assert_eq!(mistakes, ["20-b", "30-c"].map(|name| hook.join(name)));
    }

    #[test]
    fn a_link_in_place_of_a_folder_is_not_passed_over() {
        let worktree = tempfile::tempdir().unwrap();
        write(&worktree, "scripts/hooks/after-create/10-a", 0o755);
        for (link, to) in [
            (".wtctl/hooks", "gone"),
            ("web/.wtctl/hooks/after-create", "gone"),
            ("apps/api/.wtctl", "scripts"),
        ] {
            let link = worktree.path().join(link);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink(worktree.path().join(to), link).unwrap();
        }
        let found = find(&worktree);
        assert_eq!(steps(&found), NONE);
        let mistakes = found.mistakes.into_iter();
        let mistakes: Vec<_> = mistakes.map(|mistake| mistake.path).collect();
        let expected = [
            ".wtctl/hooks",
            "apps/api/.wtctl",
            "web/.wtctl/hooks/after-create",
        ];
        assert_eq!(mistakes, expected.map(|path| worktree.path().join(path)));
    }
}
