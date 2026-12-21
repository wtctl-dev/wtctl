//! What the tests of several modules need.

use std::fs;
use std::sync::LazyLock;

use jsonschema::Validator;

use crate::settings::Project;
use crate::{Config, NAME, Problem, ReadError, SCHEMA, read};

pub(crate) fn worktree(files: &[(&str, &str)]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let file = root.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    root
}

/// The problems of a config that consists of `files`.
pub(crate) fn problems(files: &[(&str, &str)]) -> Vec<Problem> {
    match read(worktree(files).path(), None) {
        Err(ReadError::Invalid(problems)) => problems,
        other => panic!("{other:?}"),
    }
}

/// A config whose fourth line is the first one of `namespaces`.
pub(crate) fn config(namespaces: &str) -> String {
    format!("project: w8n3r6ty\nbase_branch: \"main\"\nnamespaces:\n{namespaces}")
}

/// Reads a config that breaks no rule.
pub(crate) fn read_text(text: &str) -> Config {
    let config = read(worktree(&[(NAME, text)]).path(), None).unwrap();
    // Other settings are ignored here, but the schema refuses them.
    if Project::from_root(NAME, text).unknown.is_empty() {
        assert_ne!(is_accepted_by_schema(text), Some(false), "{text}");
    }
    config
}

/// Whether a config keeps to the schema. This cannot be told of one that has no
/// form in JSON, such as one that is not YAML or holds the number `.inf`.
pub(crate) fn is_accepted_by_schema(text: &str) -> Option<bool> {
    static VALIDATOR: LazyLock<Validator> =
        LazyLock::new(|| jsonschema::draft7::new(&serde_json::from_str(SCHEMA).unwrap()).unwrap());

    let config = serde_saphyr::from_str(text).ok()?;
    Some(VALIDATOR.is_valid(&config))
}

/// Who refuses a config that breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefusedBy {
    /// Our own checks and the schema.
    Both,
    /// Our own checks. The schema cannot express the rule.
    OnlyUs,
}

/// A config that breaks one rule, and the one problem that is found.
pub(crate) struct Case<'a> {
    pub(crate) text: String,
    pub(crate) line: Option<u64>,
    pub(crate) key: &'a str,
    /// Some words of the message.
    pub(crate) words: &'a str,
    pub(crate) refused_by: RefusedBy,
}

impl Case<'_> {
    /// Checks a root config that is the only one.
    pub(crate) fn check(&self) {
        self.check_in(NAME, &[]);
    }

    /// Checks the config as the file `name`, in a worktree that also has
    /// `others`.
    pub(crate) fn check_in(&self, name: &str, others: &[(&str, &str)]) {
        let Self { text, .. } = self;
        let found = problems(&[&[(name, text.as_str())], others].concat());
        let [problem] = found.as_slice() else {
            panic!("{text}\n{found:?}");
        };
        let place = (problem.line, problem.key.as_deref().unwrap_or_default());
        assert_eq!(place, (self.line, self.key), "{text}\n{problem}");
        let message = problem.to_string();
        assert!(message.contains(self.words), "{text}\n{message}");
        assert!(!message.contains(char::is_control), "{message}");

        let refused_by = match is_accepted_by_schema(text) {
            Some(false) => RefusedBy::Both,
            Some(true) | None => RefusedBy::OnlyUs,
        };
        assert_eq!(refused_by, self.refused_by, "{text}");
    }
}
