//! What the tests of several modules need.

use std::fs;

use crate::{Config, NAME, Problem, ReadError, read};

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

pub(crate) fn read_text(text: &str) -> Config {
    read(worktree(&[(NAME, text)]).path(), None).unwrap()
}

/// Checks the line, the key and some words of the one problem that there is.
pub(crate) fn assert_problem(files: &[(&str, &str)], line: Option<u64>, key: &str, words: &str) {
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
pub(crate) type Case<'a> = (String, Option<u64>, &'a str, &'a str);

pub(crate) fn assert_problems(cases: &[Case]) {
    for (text, line, key, words) in cases {
        assert_problem(&[(NAME, text)], *line, key, words);
    }
}
