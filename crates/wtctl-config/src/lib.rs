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
use wtctl_model::Id;

use settings::{Report, Settings};

/// The name `create` gives the config.
pub const NAME: &str = "wtctl.yaml";

/// Every name a config can have.
const NAMES: [&str; 3] = [NAME, "wtctl.yml", "wtctl.toml"];

/// What the config of a project says.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    /// The file it was read from.
    pub file: PathBuf,
    pub project: Id,
    pub namespaces: BTreeMap<String, Namespace>,
}

/// One app of the project.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Namespace {
    /// Its folder below the root of the worktree, with `/` between the parts,
    /// or `.` for the root.
    pub path: String,
    pub variables: BTreeMap<String, String>,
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
}

/// Finds the config at the root of a worktree.
#[must_use]
pub fn find(root: &Path) -> Option<PathBuf> {
    find_all(root).next()
}

fn find_all(root: &Path) -> impl Iterator<Item = PathBuf> {
    NAMES
        .iter()
        .map(|name| root.join(name))
        // Unlike `exists`, this also finds a link that leads nowhere.
        .filter(|path| path.symlink_metadata().is_ok())
}

/// Reads the one config at the root of a worktree. Settings it does not know
/// are ignored, because a branch can hold a config for another version of wtctl.
pub fn read(root: &Path) -> Result<Config, ReadError> {
    let file = the_one_file(root)?;
    let (settings, report) = read_file(&file)?;
    finish(file, settings, report.problems)
}

/// Reads the config like `read`, and also refuses settings it does not know and
/// folders that are not there.
pub fn validate(root: &Path) -> Result<Config, ReadError> {
    let file = the_one_file(root)?;
    let (settings, report) = read_file(&file)?;
    let name = file.display().to_string();
    let missing = report
        .folders
        .iter()
        .filter_map(|folder| Some(folder.problem(&name, missing_folder(root, &folder.path)?)));
    let mut problems: Vec<_> = missing.collect();
    problems.extend(report.problems);
    problems.extend(report.unknown);
    finish(file, settings, problems)
}

/// Says what is wrong when `path` does not name a folder below `root`. A file
/// system that ignores case also finds a folder whose name is written in another
/// way, but a command that is run in it would not find its namespace.
fn missing_folder(root: &Path, path: &str) -> Option<String> {
    let mut folder = root.to_owned();
    let mut names = Vec::new();
    for part in path.split('/').filter(|part| *part != ".") {
        let name = name_on_disk(&folder, part).unwrap_or_else(|| part.to_owned());
        folder.push(&name);
        names.push(name);
    }
    let is_there = folder.is_dir();
    let real = names.join("/");
    if is_there && (path == "." || real == path) {
        None
    } else if is_there {
        Some(format!(
            "there is no folder `{path}`, but there is `{real}`"
        ))
    } else {
        Some(format!("there is no folder `{path}`"))
    }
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

fn the_one_file(root: &Path) -> Result<PathBuf, ReadError> {
    let mut found = find_all(root);
    let Some(file) = found.next() else {
        return Err(ReadError::NotFound(root.to_owned()));
    };
    let others: Vec<_> = found.map(|path| path.display().to_string()).collect();
    if others.is_empty() {
        return Ok(file);
    }
    Err(unusable(
        &file,
        format!(
            "there can be only one config, but there is also {}; delete all but one",
            others.join(" and ")
        ),
    ))
}

fn read_file(file: &Path) -> Result<(Settings, Report), ReadError> {
    if file
        .extension()
        .is_some_and(|extension| extension == "toml")
    {
        let message = "TOML is not supported yet; write it in YAML, as `wtctl.yaml`";
        return Err(unusable(file, message.to_owned()));
    }
    let text =
        fs::read_to_string(file).map_err(|e| unusable(file, format!("cannot read it: {e}")))?;
    Ok(settings::read(&file.display().to_string(), &text))
}

/// The error for a file that is wrong as a whole.
fn unusable(file: &Path, message: String) -> ReadError {
    ReadError::Invalid(vec![Problem {
        file: file.display().to_string(),
        line: None,
        key: None,
        message,
    }])
}

fn finish(
    file: PathBuf,
    settings: Settings,
    mut problems: Vec<Problem>,
) -> Result<Config, ReadError> {
    match settings.project {
        Some(project) if problems.is_empty() => Ok(Config {
            file,
            project,
            namespaces: settings.namespaces,
        }),
        _ => {
            problems.sort_by_key(|problem| (problem.line.is_none(), problem.line));
            Err(ReadError::Invalid(problems))
        }
    }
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
        r#"# The config of wtctl, https://wtctl.dev. Commit this file.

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

    /// The problems of a config that consists of `files`.
    fn problems(files: &[(&str, &str)]) -> Vec<Problem> {
        let root = tempfile::tempdir().unwrap();
        for (name, text) in files {
            fs::write(root.path().join(name), text).unwrap();
        }
        match read(root.path()) {
            Err(ReadError::Invalid(problems)) => problems,
            other => panic!("{other:?}"),
        }
    }

    /// A config whose fourth line is the first one of `namespaces`.
    fn config(namespaces: &str) -> String {
        format!("project: w8n3r6ty\nbase_branch: \"main\"\nnamespaces:\n{namespaces}")
    }

    fn read_text(text: &str) -> Config {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join(NAME), text).unwrap();
        read(root.path()).unwrap()
    }

    #[test]
    fn a_created_config_can_be_read() {
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(read(root.path()), Err(ReadError::NotFound(_))));

        let file = root.path().join(NAME);
        let project = create(&file, r#"fix/"on" #1"#).unwrap();
        let app = Namespace {
            path: ".".to_owned(),
            variables: BTreeMap::new(),
        };
        let expected = Config {
            file,
            project,
            namespaces: BTreeMap::from([("app".to_owned(), app)]),
        };
        assert_eq!(validate(root.path()).unwrap(), expected);
    }

    /// The text of a config, then the line, the key and some words of its one
    /// problem.
    type Case<'a> = (String, Option<u64>, &'a str, &'a str);

    fn assert_problems(cases: &[Case]) {
        for (text, line, key, words) in cases {
            let found = problems(&[(NAME, text)]);
            let [problem] = found.as_slice() else {
                panic!("{text}\n{found:?}");
            };
            assert_eq!(problem.line, *line, "{text}\n{problem}");
            let found = problem.key.as_deref().unwrap_or_default();
            assert_eq!(found, *key, "{text}\n{problem}");
            assert!(problem.message.contains(words), "{text}\n{problem}");
            assert!(!problem.to_string().contains(char::is_control), "{problem}");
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
        ]);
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
            let text = format!("  app:\n    path: .\n    variables:\n      A: {written}\n");
            let config = read_text(&config(&text));
            assert_eq!(config.namespaces["app"].variables["A"], value);
        }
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
            assert_eq!(missing_folder(root.path(), path).as_deref(), message);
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
