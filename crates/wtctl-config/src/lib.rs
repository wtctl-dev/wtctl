//! The project config: the committed file that describes a project to wtctl.
//! This crate knows its names and what is in it.
//!
//! It does not know about git, and it does not print.

mod settings;

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use wtctl_model::{Generator, Id};

use settings::Project;

/// The name `create` gives the config.
pub const NAME: &str = "wtctl.yaml";

/// Every name a config can have.
const NAMES: [&str; 3] = [NAME, "wtctl.yml", "wtctl.toml"];

/// What the config of a project says.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    /// The root config, as a message names it.
    pub file: String,
    pub project: Id,
    base_branch: Option<String>,
    pub namespaces: BTreeMap<String, Namespace>,
    /// The folders whose own configs are part of this one. Without `include`,
    /// there is no list.
    included: Option<Vec<String>>,
}

/// One app of the project.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Namespace {
    /// Its folder below the root of the worktree, with `/` between the parts,
    /// or `.` for the root.
    pub path: String,
    pub variables: BTreeMap<String, Value>,
}

/// Where the value of a variable comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    /// It is in the config.
    Text(String),
    /// Each environment has one of its own.
    Generated(Generator),
}

/// Why there is no config to work with.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("there is no config in {}", .0.display())]
    NotFound(PathBuf),
    /// There is at least one problem.
    #[error("the config has problems")]
    Invalid(Vec<Problem>),
}

/// Something in a config that keeps it from being used. Its fields are part of
/// the JSON output of wtctl.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub file: String,
    pub line: Option<u64>,
    /// The setting after those it is in, with dots between them.
    pub key: Option<String>,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = self.line.map(|line| format!(":{line}"));
        let key = self.key.as_ref().map(|key| format!(": {key}"));
        let text = [
            &self.file,
            line.as_deref().unwrap_or_default(),
            key.as_deref().unwrap_or_default(),
            ": ",
            &self.message,
        ]
        .concat();
        // A key or a path can hold a line break, and a problem takes one line.
        for c in text.chars() {
            if c.is_control() {
                write!(f, "{}", c.escape_default())?;
            } else {
                f.write_char(c)?;
            }
        }
        Ok(())
    }
}

impl Config {
    /// Whether the two configs mean the same, wherever they are.
    #[must_use]
    pub fn says_the_same(&self, other: &Self) -> bool {
        let Self {
            file: _,
            project,
            base_branch,
            namespaces,
            included,
        } = self;
        *project == other.project
            && *base_branch == other.base_branch
            && *namespaces == other.namespaces
            && *included == other.included
    }

    /// The namespace whose folder holds `folder`, which is relative to the root
    /// of the worktree. Of several, it is the one whose folder is the deepest.
    #[must_use]
    pub fn namespace_of(&self, folder: &Path) -> Option<(&String, &Namespace)> {
        let depth = |path: &str| {
            if path == "." {
                0
            } else {
                path.split('/').count()
            }
        };
        self.namespaces
            .iter()
            // This compares whole names of folders, and not their first letters.
            .filter(|(_, n)| n.path == "." || folder.starts_with(&n.path))
            .max_by_key(|(_, n)| depth(&n.path))
    }

    /// Whether each namespace has a config of its own.
    #[must_use]
    pub fn has_include(&self) -> bool {
        self.included.is_some()
    }

    /// A config that is in `folder`, or between it and the folder of its
    /// namespace, and is not part of this one. Whoever put it there would not
    /// expect the variables of that namespace.
    #[must_use]
    pub fn not_included(&self, root: &Path, folder: &Path) -> Option<PathBuf> {
        let end = match self.namespace_of(folder) {
            Some((_, namespace)) if namespace.path != "." => Path::new(&namespace.path),
            _ => Path::new(""),
        };
        folder
            .ancestors()
            .take_while(|f| !f.as_os_str().is_empty() && f.starts_with(end))
            .filter(|f| {
                !self
                    .included
                    .iter()
                    .flatten()
                    .any(|included| *f == Path::new(included))
            })
            .filter_map(|f| find(&root.join(f)))
            .find(|file| *file != Path::new(&self.file))
    }
}

/// Finds the config in a folder.
#[must_use]
pub fn find(folder: &Path) -> Option<PathBuf> {
    find_all(folder).next()
}

fn find_all(folder: &Path) -> impl Iterator<Item = PathBuf> {
    NAMES
        .iter()
        .map(|name| folder.join(name))
        // Unlike `exists`, this also finds a link that leads nowhere.
        .filter(|path| path.symlink_metadata().is_ok())
}

/// The paths that a config in `folder` can have. They have `/` between the parts
/// on every system, as `folder` has.
#[must_use]
pub fn paths_in(folder: &str) -> [String; 3] {
    NAMES.map(|name| {
        if folder == "." {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        }
    })
}

/// A config as it was found. Nothing is known yet about what is in it.
pub struct Source {
    /// What to call it in a message.
    pub file: String,
    /// Or why there is none.
    pub text: Result<String, String>,
}

/// The configs of a project, while they are being put together. Where they come
/// from is up to the caller.
pub struct Parts {
    file: String,
    project: Project,
}

impl Parts {
    /// Starts with the configs that were found at the root. There is nothing to
    /// start with when there are none.
    #[must_use]
    pub fn new(found: Vec<Source>) -> Option<Self> {
        let file = found.first()?.file.clone();
        let project = match only_one(found)? {
            Ok((file, text)) => Project::from_root(&file, &text),
            Err(problem) => Project::without_text(problem),
        };
        Some(Self { file, project })
    }

    /// The name of the root config.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The folders whose configs are to be included.
    #[must_use]
    pub fn folders(&self) -> Vec<String> {
        let folders = self.project.include.iter().flatten();
        folders.map(|folder| folder.path.clone()).collect()
    }

    /// Adds the config of each of those folders. `configs_in` gives the ones it
    /// found in a folder, or says what is wrong with the folder.
    pub fn include(&mut self, mut configs_in: impl FnMut(&str) -> Result<Vec<Source>, String>) {
        let project = &mut self.project;
        for folder in project.include.clone().unwrap_or_default() {
            match configs_in(&folder.path).map(only_one) {
                Ok(Some(Ok((file, text)))) => project.add(&folder, &file, &text),
                Ok(Some(Err(problem))) => project.add_without_text(problem),
                Ok(None) => {
                    let message = format!("there is no config in `{}`", folder.path);
                    project.problems.push(folder.problem(message));
                }
                Err(message) => project.problems.push(folder.problem(message)),
            }
        }
    }

    /// Settings that wtctl does not know are ignored, because a branch can hold
    /// a config for another version of wtctl.
    pub fn finish(self) -> Result<Config, ReadError> {
        let Self { file, project } = self;
        let mut problems = project.problems;
        match project.id {
            Some(id) if problems.is_empty() => Ok(Config {
                file,
                project: id,
                base_branch: project.base_branch,
                namespaces: project.namespaces,
                included: project
                    .include
                    .map(|folders| folders.into_iter().map(|f| f.path).collect()),
            }),
            _ => {
                // File by file, and each from its top.
                let files = project.files;
                problems.sort_by_key(|problem| {
                    let file = files.iter().position(|file| *file == problem.file);
                    (file, problem.line.is_none(), problem.line)
                });
                Err(ReadError::Invalid(problems))
            }
        }
    }
}

/// The name and the text of the one config in a folder, if there is a config.
fn only_one(found: Vec<Source>) -> Option<Result<(String, String), Problem>> {
    let mut found = found.into_iter();
    let Source { file, text } = found.next()?;
    let others: Vec<_> = found.map(|other| other.file).collect();
    let text = if !others.is_empty() {
        Err(format!(
            "there can be only one config, but there is also {}; delete all but one",
            others.join(" and ")
        ))
    } else if Path::new(&file)
        .extension()
        .is_some_and(|extension| extension == "toml")
    {
        Err("TOML is not supported yet; write it in YAML, as `wtctl.yaml`".to_owned())
    } else {
        text
    };
    Some(match text {
        Ok(text) => Ok((file, text)),
        Err(message) => Err(Problem {
            file,
            line: None,
            key: None,
            message,
        }),
    })
}

/// Reads the config from the files of the worktree with this root. `file` takes
/// the place of the root config.
pub fn read(root: &Path, file: Option<&Path>) -> Result<Config, ReadError> {
    parts(root, file)?.finish()
}

/// Reads the config like `read`, and also refuses settings it does not know,
/// configs that could not be read from the base branch, and folders in which a
/// command would not find its namespace. `is_repository`
/// says whether a folder is the root of a repository.
pub fn validate(
    root: &Path,
    file: Option<&Path>,
    is_repository: impl Fn(&Path) -> bool,
) -> Result<Config, ReadError> {
    let mut parts = parts(root, file)?;
    let project = &mut parts.project;
    for folder in &project.folders {
        if let Some(message) = wrong_folder(root, &folder.path) {
            project.problems.push(folder.problem(message));
        }
    }
    for folder in project.include.iter().flatten() {
        // Without a config in it, the folder is a problem already.
        if find(&root.join(&folder.path)).is_some()
            && let Some(message) = wrong_folder(root, &folder.path)
                .or_else(|| other_repository(root, &folder.path, &is_repository))
        {
            project.problems.push(folder.problem(message));
        }
    }
    let folders = project.include.iter().flatten().map(|f| f.path.as_str());
    // A file that takes the place of the root config is never read from there.
    for folder in folders.chain(file.is_none().then_some("")) {
        if let Some(file) = find(&root.join(folder))
            && file.is_symlink()
        {
            project.problems.push(Problem {
                file: file.display().to_string(),
                line: None,
                key: None,
                message: "it is a symbolic link, and could not be read from the base branch; put \
                          the file itself here"
                    .to_owned(),
            });
        }
    }
    project.problems.append(&mut project.unknown);
    parts.finish()
}

/// The base branch that the root config of a worktree names, if it names one.
/// Other problems of that config do not matter. It is an error when they leave
/// open what the name is, because any guess could be another branch.
pub fn base_branch(root: &Path) -> Result<Option<String>, ReadError> {
    match Parts::new(on_disk(root)) {
        Some(parts) if !parts.project.is_base_branch_known => {
            parts.finish().map(|config| config.base_branch)
        }
        Some(parts) => Ok(parts.project.base_branch),
        None => Ok(None),
    }
}

fn parts(root: &Path, file: Option<&Path>) -> Result<Parts, ReadError> {
    let found = match file {
        Some(file) if !file.exists() => Vec::new(),
        Some(file) => vec![source(file)],
        None => on_disk(root),
    };
    let Some(mut parts) = Parts::new(found) else {
        return Err(ReadError::NotFound(file.unwrap_or(root).to_owned()));
    };
    parts.include(|folder| {
        let found = on_disk(&root.join(folder));
        if found.is_empty()
            && let Some(message) = wrong_folder(root, folder)
        {
            return Err(message);
        }
        Ok(found)
    });
    Ok(parts)
}

fn on_disk(folder: &Path) -> Vec<Source> {
    find_all(folder).map(|file| source(&file)).collect()
}

fn source(file: &Path) -> Source {
    Source {
        file: file.display().to_string(),
        text: fs::read_to_string(file).map_err(|e| format!("cannot read it: {e}")),
    }
}

/// Says what is wrong when `path` is not the real name of a folder below `root`.
/// A folder is also found through a symbolic link, or in another case where the
/// file system ignores that. But a command that is run in it gets the real name,
/// and would not find its namespace, or would take that of a folder around it.
fn wrong_folder(root: &Path, path: &str) -> Option<String> {
    let mut folder = root.to_owned();
    let mut names = Vec::new();
    for part in path.split('/').filter(|part| *part != ".") {
        let name = name_on_disk(&folder, part).unwrap_or_else(|| part.to_owned());
        folder.push(&name);
        names.push(name);
    }
    if !folder.is_dir() {
        return Some(format!("there is no folder `{path}`"));
    }
    let name = names.join("/");
    if let (Ok(root), Ok(real)) = (root.canonicalize(), folder.canonicalize())
        && real != root.join(&name)
    {
        return Some(match real.strip_prefix(&root) {
            Ok(real) if real.as_os_str().is_empty() => {
                format!("`{path}` is a symbolic link to the root; write `.`")
            }
            Ok(real) => {
                let real = real.display();
                format!("`{path}` leads through a symbolic link; write `{real}`")
            }
            Err(_) => format!("`{path}` leads out of the worktree, through a symbolic link"),
        });
    }
    (path != "." && name != path)
        .then(|| format!("there is no folder `{path}`, but there is `{name}`"))
}

/// Says so when the folder belongs to another repository than `root`. A command
/// that is run in it would take its config for a root config.
fn other_repository(
    root: &Path,
    path: &str,
    is_repository: impl Fn(&Path) -> bool,
) -> Option<String> {
    let repository = Path::new(path)
        .ancestors()
        .find(|f| !f.as_os_str().is_empty() && is_repository(&root.join(f)))?;
    Some(format!(
        "`{}` is a repository of its own, in which this project is not found; a project with an \
         app in it has to use `namespaces` in place of `include`",
        repository.display()
    ))
}

/// The name of an entry of `folder` that is `name`, or differs from it only in
/// case.
fn name_on_disk(folder: &Path, name: &str) -> Option<String> {
    let entries = fs::read_dir(folder).ok()?;
    let names: Vec<_> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let same = names.iter().find(|n| *n == name);
    let lower = name.to_lowercase();
    same.or_else(|| names.iter().find(|n| n.to_lowercase() == lower))
        .cloned()
}

/// Creates the config at `path` for a new project, and returns the ID it made
/// up. It never overwrites a file: if there is one, the error is of the kind
/// `AlreadyExists`.
pub fn create(path: &Path, base_branch: &str) -> io::Result<Id> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes)?;
    let project = Id::from_random(bytes);

    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let written = file
        .write_all(content(&project, base_branch).as_bytes())
        // Some file systems report a full disk only now.
        .and_then(|()| file.sync_all());
    if let Err(error) = written {
        // Part of a config would keep the next attempt from making a whole one.
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(project)
}

fn content(project: &Id, base_branch: &str) -> String {
    // In quotes, because YAML does not read every name as text: `on` is a
    // boolean, and `#` can start a comment.
    let base_branch = base_branch.replace('\\', r"\\").replace('"', r#"\""#);
    format!(
        r#"# The config of wtctl, https://wtctl.dev. Commit this file. A change
# takes effect once it is committed on the base branch.

# Identifies this project to wtctl. Do not change it.
project: {project}

# The branch that new work starts from.
base_branch: "{base_branch}"

# The apps of this project. Each has a name, the folder it is in, and its
# environment variables, which `wtctl env` prints.
namespaces:
  app:
    path: .
    # variables:
    #   LOG_LEVEL: debug
"#
    )
}

#[cfg(test)]
mod tests {
    use wtctl_model::PortRange;

    use super::*;

    #[test]
    fn a_branch_name_is_written_as_text() {
        let text = content(&Id::from_random([0; 8]), r#"fix/"on" #1"#);
        assert!(
            text.contains("\nbase_branch: \"fix/\\\"on\\\" #1\"\n"),
            "{text}"
        );
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(NAME);
        fs::write(&path, "mine").unwrap();

        let error = create(&path, "main").unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    }

    fn worktree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let file = root.path().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        root
    }

    /// The problems of a config that consists of `files`.
    fn problems(files: &[(&str, &str)]) -> Vec<Problem> {
        match read(worktree(files).path(), None) {
            Err(ReadError::Invalid(problems)) => problems,
            other => panic!("{other:?}"),
        }
    }

    /// A config whose fourth line is the first one of `namespaces`.
    fn config(namespaces: &str) -> String {
        format!("project: w8n3r6ty\nbase_branch: \"main\"\nnamespaces:\n{namespaces}")
    }

    fn read_text(text: &str) -> Config {
        read(worktree(&[(NAME, text)]).path(), None).unwrap()
    }

    #[test]
    fn a_created_config_can_be_read() {
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(
            read(root.path(), None),
            Err(ReadError::NotFound(_))
        ));

        let file = root.path().join(NAME);
        let project = create(&file, r#"fix/"on" #1"#).unwrap();
        let app = Namespace {
            path: ".".to_owned(),
            variables: BTreeMap::new(),
        };
        let expected = Config {
            file: file.display().to_string(),
            project,
            base_branch: Some(r#"fix/"on" #1"#.to_owned()),
            namespaces: BTreeMap::from([("app".to_owned(), app)]),
            included: None,
        };
        assert_eq!(validate(root.path(), None, |_| false).unwrap(), expected);
    }

    /// Checks the line, the key and some words of the one problem that there is.
    fn assert_problem(files: &[(&str, &str)], line: Option<u64>, key: &str, words: &str) {
        let found = problems(files);
        let [problem] = found.as_slice() else {
            panic!("{files:?}\n{found:?}");
        };
        let place = (problem.line, problem.key.as_deref().unwrap_or_default());
        assert_eq!(place, (line, key), "{files:?}\n{problem}");
        let text = problem.to_string();
        assert!(text.contains(words), "{files:?}\n{text}");
        assert!(!text.contains(char::is_control), "{text}");
    }

    /// The text of a config, then the line, the key and some words of its one
    /// problem.
    type Case<'a> = (String, Option<u64>, &'a str, &'a str);

    fn assert_problems(cases: &[Case]) {
        for (text, line, key, words) in cases {
            assert_problem(&[(NAME, text)], *line, key, words);
        }
    }

    #[test]
    fn every_broken_rule_for_a_project_or_a_namespace_is_a_problem() {
        let path = |path: &str| config(&format!("  app:\n    path: {path}\n"));
        let project = |line: &str| format!("{line}\nnamespaces: {{app: {{path: .}}}}\n");

        assert_problems(&[
            (project("project: \"w"), Some(1), "", "not valid YAML"),
            (project("- 1"), Some(2), "", "not valid YAML"),
            ("[]".to_owned(), Some(1), "", "must hold settings"),
            (project("[a]: 1"), Some(1), "", "must be a text"),
            (project("# nothing"), None, "", "no `project`"),
            (project("project:"), None, "", "no `project`"),
            (project("project: My App"), Some(1), "project", "My App"),
            (project("project: 12345678"), Some(1), "project", "not a"),
            (project("project: [a]"), Some(1), "project", "single text"),
            (
                project("project: w8n3r6ty\nbase_branch: [a]"),
                Some(2),
                "base_branch",
                "single text",
            ),
            (
                project("project: w8n3r6ty\nbase_branch:"),
                Some(2),
                "base_branch",
                "no value",
            ),
            ("project: w8n3r6ty".to_owned(), None, "", "no namespace"),
            (config(""), Some(3), "namespaces", "no namespace"),
            (config("  {}"), Some(3), "namespaces", "no namespace"),
            (config("  - app"), Some(4), "namespaces", "must hold"),
            (config("  app:"), Some(4), "namespaces.app", "no `path`"),
            (
                config("  Web: {path: .}"),
                Some(4),
                "namespaces.Web",
                "lower-case",
            ),
            (
                config("  1st: {path: .}"),
                Some(4),
                "namespaces.1st",
                "a letter",
            ),
            (
                config(&format!("  {}: {{path: .}}", "a".repeat(33))),
                Some(4),
                &format!("namespaces.{}", "a".repeat(33)),
                "32",
            ),
            (path(""), Some(4), "namespaces.app", "no `path`"),
            (path("''"), Some(5), "namespaces.app.path", "empty"),
            (path("/srv"), Some(5), "namespaces.app.path", "absolute"),
            (
                path(r#""/a\nb""#),
                Some(5),
                "namespaces.app.path",
                "absolute",
            ),
            (path("a/../.."), Some(5), "namespaces.app.path", "`..`"),
            (
                config("  a: {path: apps/web}\n  b:\n    path: ./apps/web/\n"),
                Some(6),
                "namespaces.b.path",
                "folder of `a`",
            ),
            (
                path(".\n    path: apps"),
                Some(6),
                "namespaces.app.path",
                "first on line 5",
            ),
        ]);
    }

    #[test]
    fn every_broken_rule_for_a_variable_is_a_problem() {
        let variable = |line: &str| {
            config(&format!(
                "  app:\n    path: .\n    variables:\n      {line}\n"
            ))
        };

        assert_problems(&[
            (
                variable("1ST: a"),
                Some(7),
                "namespaces.app.variables.1ST",
                "a digit",
            ),
            (
                variable("A-B: a"),
                Some(7),
                "namespaces.app.variables.A-B",
                "underscores",
            ),
            (
                variable("WTCTL_A: a"),
                Some(7),
                "namespaces.app.variables.WTCTL_A",
                "kept",
            ),
            (
                variable("A:"),
                Some(7),
                "namespaces.app.variables.A",
                "no value",
            ),
            (
                variable("A: \"a\\0b\""),
                Some(7),
                "namespaces.app.variables.A",
                "NUL",
            ),
            (
                variable("A: [a]"),
                Some(7),
                "namespaces.app.variables.A",
                "single text",
            ),
            (
                variable("A: a\n      A: b"),
                Some(8),
                "namespaces.app.variables.A",
                "first on line 7",
            ),
            (
                variable("A: {range: web}"),
                Some(7),
                "namespaces.app.variables.A",
                "no `generate`",
            ),
            (
                variable("A:\n        generate: prot"),
                Some(8),
                "namespaces.app.variables.A.generate",
                "`prot`",
            ),
            (
                variable("A: {generate: }"),
                Some(7),
                "namespaces.app.variables.A.generate",
                "no value",
            ),
            (
                variable("A: {generate: port, secret: true}"),
                Some(7),
                "namespaces.app.variables.A.secret",
                "no such option",
            ),
            (
                variable("A: {generate: port, range: }"),
                Some(7),
                "namespaces.app.variables.A.range",
                "no value",
            ),
        ]);
    }

    #[test]
    fn every_broken_rule_for_the_form_with_include_is_a_problem() {
        let root = |rest: &str| format!("project: w8n3r6ty\n{rest}");
        let cases = [
            (
                "namespace: app\nnamespaces: {a: {path: .}}",
                2,
                "namespace",
                "`include`",
            ),
            (
                "variables: {}\nnamespaces: {a: {path: .}}",
                2,
                "variables",
                "`include`",
            ),
            (
                "include: [web]\nnamespaces: {a: {path: .}}",
                3,
                "namespaces",
                "`include`",
            ),
            (
                "include: [web]\nvariables: {A: a}",
                3,
                "variables",
                "`namespace`",
            ),
            (
                "include: [web]\nnamespace: App",
                3,
                "namespace",
                "lower-case",
            ),
            ("include: [web]\nnamespace:", 3, "namespace", "no value"),
            ("include:", 2, "include", "no folder"),
            ("include: web", 2, "include", "a list"),
            ("include:\n- web\n- ..", 4, "include", "`..`"),
            ("include:\n- web\n- ./", 4, "include", "the root"),
            ("include:\n- web\n-", 4, "include", "empty"),
            ("include:\n- web\n- web/", 4, "include", "first on line 3"),
            ("include:\n- web\n- api", 4, "include", "no folder `api`"),
            (
                "include:\n- web\n- docs",
                4,
                "include",
                "no config in `docs`",
            ),
        ];
        for (text, line, key, words) in cases {
            let web = ("web/wtctl.yml", "namespace: web");
            let files = [(NAME, &*root(text)), web, ("docs/a", "")];
            assert_problem(&files, Some(line), key, words);
        }
    }

    #[test]
    fn every_broken_rule_for_an_included_config_is_a_problem() {
        let root = "project: w8n3r6ty\ninclude: [web]\nnamespace: app\n";
        let cases = [
            ("", None, "", "no `namespace`"),
            ("namespace: [web]", Some(1), "namespace", "single text"),
            ("namespace: app", Some(1), "namespace", "wtctl.yaml already"),
            (
                "namespace: web\nproject: w8n3r6ty",
                Some(2),
                "project",
                "root",
            ),
            (
                "namespace: web\nbase_branch: a",
                Some(2),
                "base_branch",
                "root",
            ),
            ("namespace: web\ninclude: [a]", Some(2), "include", "root"),
            (
                "namespace: web\nnamespaces: {}",
                Some(2),
                "namespaces",
                "one",
            ),
            ("namespace: web\npath: .", Some(2), "path", "remove"),
            (
                "namespace: web\nvariables: {A: }",
                Some(2),
                "variables.A",
                "no value",
            ),
        ];
        for (text, line, key, words) in cases {
            assert_problem(&[(NAME, root), ("web/wtctl.yaml", text)], line, key, words);
        }
    }

    #[test]
    fn both_forms_give_the_same_namespaces() {
        let one_file = config(
            "  app: {path: ., variables: {A: 1}}\n  \
             web: {path: apps/web, variables: {A: 2, B: {generate: port, range: web}}}\n",
        );
        let root = "project: w8n3r6ty\ninclude: [./apps/web/]\nnamespace: app\nvariables: {A: 1}";
        let web = "namespace: web\nvariables: {A: 2, B: {range: web, generate: port}}";
        let split = worktree(&[(NAME, root), ("apps/web/wtctl.yaml", web)]);

        let split = validate(split.path(), None, |_| false).unwrap();
        assert_eq!(split.namespaces, read_text(&one_file).namespaces);
        assert_eq!(split.included.unwrap(), ["apps/web"]);
    }

    #[test]
    fn a_project_does_not_need_an_app_at_the_root() {
        let root = "project: w8n3r6ty\ninclude: [web]";
        let files = worktree(&[(NAME, root), ("web/wtctl.yaml", "namespace: web")]);
        let config = read(files.path(), None).unwrap();
        assert_eq!(config.namespaces.keys().collect::<Vec<_>>(), ["web"]);
    }

    #[test]
    fn every_problem_is_found_in_the_order_of_the_file() {
        let text = config("  Web:\n    variables:\n      1ST: a\n  web:\n    path: /srv\n");
        let found = problems(&[(NAME, &text["project: w8n3r6ty\n".len()..])]);
        let found: Vec<_> = found
            .iter()
            .map(|p| (p.line, p.key.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(
            found,
            [
                (Some(3), "namespaces.Web"),
                (Some(3), "namespaces.Web"),
                (Some(5), "namespaces.Web.variables.1ST"),
                (Some(7), "namespaces.web.path"),
                (None, ""),
            ]
        );
    }

    #[test]
    fn a_value_is_taken_as_it_is_written() {
        let values = [
            ("1.10", "1.10"),
            ("0x1F", "0x1F"),
            ("1234e567", "1234e567"),
            (".inf", ".inf"),
            ("on", "on"),
            ("\"\"", ""),
            ("'null'", "null"),
            ("${A} # a", "${A}"),
        ];
        for (written, value) in values {
            let text = format!(
                "  app:\n    path: .\n    variables:\n      A: {written}\n      B: {{generate: port}}\n"
            );
            let config = read_text(&config(&text));
            let variables = &config.namespaces["app"].variables;
            assert_eq!(variables["A"], Value::Text(value.to_owned()));
        }
    }

    const fn port(range: PortRange) -> Value {
        Value::Generated(Generator::Port { range })
    }

    #[test]
    fn a_generator_is_told_from_a_text_wherever_it_is_written() {
        let text = "
.ports: &ports
  A: 1.10
  B: &port {generate: port}
project: w8n3r6ty
namespaces:
  api: {path: api, variables: *ports}
  web: {path: web, variables: {<<: *ports, C: *port, D: 1.10, D: {generate: port}}}
";
        // That `D` is there twice is the only problem.
        assert_problem(
            &[(NAME, text)],
            Some(8),
            "namespaces.web.variables.D",
            "twice",
        );

        let text = text.replace(", D: {generate: port}", "");
        let namespaces = read_text(&text).namespaces;
        let text = || Value::Text("1.10".to_owned());
        let expected = [("A", text()), ("B", port(PortRange::Common))];
        let expected = expected.map(|(name, value)| (name.to_owned(), value));
        assert_eq!(namespaces["api"].variables, BTreeMap::from(expected));
        let web = &namespaces["web"].variables;
        assert_eq!(web["B"], port(PortRange::Common));
        assert_eq!(web["C"], port(PortRange::Common));
        assert_eq!(web["D"], text());

        // One name is written once and used for both, also inside of settings
        // that are used again themselves.
        let text = "
.apps: &apps
  api: {path: api, variables: {&name A: 1.10}}
  web: {path: web, variables: {*name : {generate: port}}}
project: w8n3r6ty
namespaces: *apps
";
        let namespaces = read_text(text).namespaces;
        let api = &namespaces["api"].variables;
        assert_eq!(api["A"], Value::Text("1.10".to_owned()));
        assert_eq!(namespaces["web"].variables["A"], port(PortRange::Common));
    }

    #[test]
    fn only_validate_refuses_a_range_that_does_not_exist() {
        let with = |range: &str| {
            let variables = format!("{{A: {{generate: port, range: {range}}}}}");
            let app = format!("  app: {{path: ., variables: {variables}}}\n");
            worktree(&[(NAME, &config(&app))])
        };

        for (range, meant) in [
            ("web", PortRange::Web),
            ("database", PortRange::Database),
            ("wbe", PortRange::Common),
        ] {
            let config = read(with(range).path(), None).unwrap();
            assert_eq!(config.namespaces["app"].variables["A"], port(meant));
        }

        validate(with("web").path(), None, |_| false).unwrap();
        let refused = validate(with("wbe").path(), None, |_| false);
        let Err(ReadError::Invalid(problems)) = refused else {
            panic!("{refused:?}");
        };
        let [problem] = problems.as_slice() else {
            panic!("{problems:?}");
        };
        for name in ["`wbe`", "`web`", "`database`", "variables.A.range"] {
            assert!(problem.to_string().contains(name), "{problem}");
        }
    }

    #[test]
    fn the_base_branch_is_never_guessed() {
        let known = [
            ("project: 1", None),
            ("", None),
            ("base_branch: a\nproject: [b]", Some("a")),
            ("base_branch: a\nnamespaces: {app", Some("a")),
        ];
        for (text, name) in known {
            let files = worktree(&[(NAME, text)]);
            assert_eq!(
                base_branch(files.path()).unwrap().as_deref(),
                name,
                "{text}"
            );
        }
        for text in [
            "- a",
            "project: [a]\nbase_branch: a",
            "namespaces: {app\nbase_branch: a",
            "base_branch: \"a",
            "base_branch:",
            "base_branch: a\nbase_branch: b",
            "base_branch: a\nbase_branch: b\nnamespaces: {app",
        ] {
            assert!(
                base_branch(worktree(&[(NAME, text)]).path()).is_err(),
                "{text}"
            );
        }
        let two = worktree(&[(NAME, "base_branch: a"), ("wtctl.yml", "base_branch: a")]);
        assert!(base_branch(two.path()).is_err());
    }

    #[test]
    fn an_unknown_setting_is_ignored() {
        for value in ["1e999", ".nan", "{a: 1, a: [2]}", "!new {a: 1}", ""] {
            let text = config(&format!("  app:\n    path: .\n    later: {value}\n"));
            assert_eq!(read_text(&text).namespaces["app"].path, ".");
        }
    }

    #[test]
    fn a_folder_has_to_be_there_in_the_same_case() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("Apps/web")).unwrap();
        fs::write(root.path().join("file"), "").unwrap();

        for (path, message) in [
            (".", None),
            ("Apps/web", None),
            (
                "apps/WEB",
                Some("there is no folder `apps/WEB`, but there is `Apps/web`"),
            ),
            ("Apps/api", Some("there is no folder `Apps/api`")),
            ("file", Some("there is no folder `file`")),
        ] {
            assert_eq!(wrong_folder(root.path(), path).as_deref(), message);
        }
    }

    #[test]
    fn a_folder_belongs_to_the_deepest_namespace_around_it() {
        let nested = "  web: {path: ./apps/web/}\n  api: {path: apps/web/api}\n";
        let with_root = read_text(&config(&format!("  app: {{path: .}}\n{nested}")));
        let without_root = read_text(&config(nested));

        for (folder, namespace) in [
            ("", None),
            ("docs", None),
            ("apps", None),
            ("apps/web-admin", None),
            ("apps/web", Some("web")),
            ("apps/web/src/", Some("web")),
            ("apps/web/api/src", Some("api")),
        ] {
            let found = |config: &Config| {
                let (name, _) = config.namespace_of(Path::new(folder))?;
                Some(name.clone())
            };
            assert_eq!(found(&without_root).as_deref(), namespace, "{folder}");
            let namespace = namespace.unwrap_or("app");
            assert_eq!(found(&with_root).as_deref(), Some(namespace), "{folder}");
        }
    }

    #[test]
    fn only_one_config_in_yaml_is_read() {
        let found = problems(&[(NAME, ""), ("wtctl.yml", "")]);
        assert!(found[0].file.ends_with("wtctl.yaml"), "{found:?}");
        assert!(found[0].message.contains("wtctl.yml;"), "{found:?}");

        let found = problems(&[("wtctl.toml", "project = \"w8n3r6ty\"\n")]);
        assert!(found[0].file.ends_with("wtctl.toml"), "{found:?}");
        assert!(
            found[0].message.contains("TOML is not supported yet"),
            "{found:?}"
        );
    }
}
