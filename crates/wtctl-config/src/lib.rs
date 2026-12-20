//! The project config: the committed file that describes a project to wtctl.
//! This crate knows its names and what is in it.
//!
//! It does not know about git, and it does not print.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use wtctl_model::Id;

/// The name `create` gives the config.
pub const NAME: &str = "wtctl.yaml";

/// Every name a config can have.
const NAMES: [&str; 3] = [NAME, "wtctl.yml", "wtctl.toml"];

/// Finds the config at the root of a worktree.
#[must_use]
pub fn find(root: &Path) -> Option<PathBuf> {
    NAMES
        .iter()
        .map(|name| root.join(name))
        // Unlike `exists`, this also finds a link that leads nowhere.
        .find(|path| path.symlink_metadata().is_ok())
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
}
