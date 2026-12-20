//! The project config: the committed file that describes a project to wtctl.
//! This crate knows its names and what is in it.
//!
//! It does not know about git, and it does not print.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use wtctl_model::Id;

/// The name `create` gives the config.
pub const NAME: &str = "wtctl.yaml";

/// Every name a config can have.
const NAMES: [&str; 3] = [NAME, "wtctl.yml", "wtctl.toml"];

/// What the config of a project says.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub project: Id,
}

/// Why there is no config to work with.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("there is no config in {}", .0.display())]
    NotFound(PathBuf),
    /// The text names the file, or each of the files.
    #[error("{0}")]
    Invalid(String),
}

/// The settings as they are written. Those it does not know are ignored,
/// because a branch can hold a config for another version of wtctl.
#[derive(Deserialize)]
struct Settings {
    project: Option<String>,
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

/// Reads the one config at the root of a worktree.
pub fn read(root: &Path) -> Result<Config, ReadError> {
    let found: Vec<_> = find_all(root).collect();
    let [path] = found.as_slice() else {
        if found.is_empty() {
            return Err(ReadError::NotFound(root.to_owned()));
        }
        let paths: Vec<_> = found.iter().map(|p| p.display().to_string()).collect();
        return Err(ReadError::Invalid(format!(
            "there can be only one config, but there are {}; delete all but one",
            paths.join(" and ")
        )));
    };
    let invalid = |reason: &str| {
        ReadError::Invalid(format!(
            "cannot use the config {}: {reason}",
            path.display()
        ))
    };

    if path
        .extension()
        .is_some_and(|extension| extension == "toml")
    {
        return Err(invalid(
            "TOML is not supported yet; write it in YAML, as `wtctl.yaml`",
        ));
    }
    let text = fs::read_to_string(path).map_err(|e| invalid(&format!("cannot read it: {e}")))?;
    let settings: Settings =
        serde_saphyr::from_str(&text).map_err(|e| invalid(&e.without_snippet().to_string()))?;
    let Some(project) = settings.project else {
        return Err(invalid("it has no `project`, the ID of the project"));
    };
    let Some(project) = Id::parse(&project) else {
        return Err(invalid(&format!(
            "`project` is {project:?}, which is not a project ID; \
             an ID is eight lower-case letters and digits, and starts with a letter"
        )));
    };
    Ok(Config { project })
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
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_name_is_written_as_text() {
        let text = content(&Id::from_random([0; 8]), r#"fix/"on" #1"#);
        assert_eq!(text.lines().last(), Some(r#"base_branch: "fix/\"on\" #1""#));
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

    /// The message of a failure to read a config that consists of `files`.
    fn failure(files: &[(&str, &str)]) -> String {
        let root = tempfile::tempdir().unwrap();
        for (name, text) in files {
            fs::write(root.path().join(name), text).unwrap();
        }
        match read(root.path()) {
            Err(ReadError::Invalid(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_created_config_can_be_read() {
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(read(root.path()), Err(ReadError::NotFound(_))));

        let project = create(&root.path().join(NAME), r#"fix/"on" #1"#).unwrap();
        assert_eq!(read(root.path()).unwrap(), Config { project });
    }

    #[test]
    fn a_file_that_is_not_yaml_is_refused() {
        let message = failure(&[("wtctl.yml", "project: w8n3r6ty\nbase_branch: \"main\n")]);
        assert!(message.contains("wtctl.yml: "), "{message}");
        assert!(message.contains("line 2"), "{message}");
        assert!(!message.contains('\n'), "{message}");
    }

    #[test]
    fn a_config_needs_a_project_id() {
        for text in ["", "# nothing\n", "project:\n", "base_branch: main\n"] {
            let message = failure(&[(NAME, text)]);
            assert!(message.contains("it has no `project`"), "{message}");
        }
        for text in ["project: My App\n", "project: 12345678\n"] {
            let message = failure(&[(NAME, text)]);
            assert!(message.contains("is not a project ID"), "{message}");
        }
    }

    #[test]
    fn only_one_config_in_yaml_is_read() {
        let good = "project: w8n3r6ty\n";
        let message = failure(&[(NAME, good), ("wtctl.yml", good)]);
        assert!(message.contains("wtctl.yaml and "), "{message}");
        assert!(message.contains("wtctl.yml;"), "{message}");

        let message = failure(&[("wtctl.toml", "project = \"w8n3r6ty\"\n")]);
        assert!(message.contains("wtctl.toml: "), "{message}");
        assert!(message.contains("TOML is not supported yet"), "{message}");
    }
}
