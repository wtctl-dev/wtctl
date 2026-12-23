use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use wtctl_model::Id;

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

# The namespace of the app at the root of the repository, which holds its
# environment variables. Each further app has one of its own: a file
# `wtctl.yaml` in its folder, with its own `namespace` and `variables`, and
# the folder in `include`.
namespace: root
# variables:
#   LOG_LEVEL: debug
# include:
#   - apps/web
"#
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::testing::{Fake, is_accepted_by_schema};
    use crate::{Config, NAME, Namespace, ReadError, read, validate};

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

    #[test]
    fn a_created_config_can_be_read() {
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(
            read(root.path(), None, &Fake),
            Err(ReadError::NotFound(_))
        ));

        let file = root.path().join(NAME);
        let project = create(&file, r#"fix/"on" #1"#).unwrap();
        let root_namespace = Namespace {
            path: ".".to_owned(),
            variables: BTreeMap::new(),
            env_files: Vec::new(),
            variants: BTreeMap::new(),
            resources: BTreeMap::new(),
            copy: Vec::new(),
        };
        let expected = Config {
            file: file.display().to_string(),
            project,
            base_branch: Some(r#"fix/"on" #1"#.to_owned()),
            worktree_folder: None,
            namespaces: BTreeMap::from([("root".to_owned(), root_namespace)]),
            order: Vec::new(),
            included: Vec::new(),
        };
        assert_eq!(
            validate(root.path(), None, |_| false, &Fake).unwrap(),
            expected
        );
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(is_accepted_by_schema(&text), Some(true));
    }
}
