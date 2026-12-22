use wtctl_model::SettingPath;

use super::folder::Folder;
use super::shape::Shape;
use crate::Problem;

/// Where a config says something.
#[derive(Clone)]
pub(crate) struct Place {
    file: String,
    pub(super) line: u64,
    key: String,
}

impl Place {
    pub(crate) fn problem(&self, message: String) -> Problem {
        Problem {
            file: self.file.clone(),
            line: Some(self.line),
            key: Some(self.key.clone()),
            message,
            missing_variable: None,
        }
    }

    /// Where a setting is that is in the one that is here.
    pub(super) fn inside(&self, path: &SettingPath, line: u64) -> Self {
        let key = match path.as_str() {
            "" => self.key.clone(),
            path => format!("{}.{path}", self.key),
        };
        let file = self.file.clone();
        Self { file, line, key }
    }
}

/// What is to be said about one file.
pub(super) struct Report {
    file: String,
    /// The setting that is being read, after those it is in.
    pub(super) keys: Vec<String>,
    /// What to say when the next thing is of the wrong kind.
    pub(super) wrong_kind: &'static str,
    /// The shape of what is about to be read.
    pub(super) shape: Shape,
    /// It is here and not in the section, because it is still of use when the
    /// reading cannot go on to the end.
    pub(super) base_branch: Option<String>,
    pub(super) problems: Vec<Problem>,
    pub(super) unknown: Vec<Problem>,
    /// The folder of each namespace, with the name of the namespace.
    pub(super) folders: Vec<(String, Folder)>,
}

impl Report {
    pub(super) fn new(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            keys: Vec::new(),
            wrong_kind: "",
            shape: Shape::default(),
            base_branch: None,
            problems: Vec::new(),
            unknown: Vec::new(),
            folders: Vec::new(),
        }
    }

    pub(super) fn at(&self, line: Option<u64>, message: impl Into<String>) -> Problem {
        Problem {
            file: self.file.clone(),
            line,
            key: (!self.keys.is_empty()).then(|| self.keys.join(".")),
            message: message.into(),
            missing_variable: None,
        }
    }

    pub(super) fn broken(&mut self, line: u64, message: impl Into<String>) {
        let problem = self.at(Some(line), message);
        self.problems.push(problem);
    }

    /// A problem of a setting at the top level that was read before.
    pub(super) fn broken_at(&mut self, key: &str, line: u64, message: &str) {
        self.keys = vec![key.to_owned()];
        self.broken(line, message);
        self.keys.clear();
    }

    pub(super) fn has_problem_with_base_branch(&self) -> bool {
        let mut keys = self.problems.iter().map(|problem| &problem.key);
        keys.any(|key| key.as_deref() == Some("base_branch"))
    }

    /// Something that is not there has no line.
    pub(super) fn missing(&mut self, message: &str) {
        let problem = self.at(None, message);
        self.problems.push(problem);
    }

    pub(super) fn place(&self, line: u64) -> Place {
        Place {
            file: self.file.clone(),
            line,
            key: self.keys.join("."),
        }
    }

    pub(super) fn folder(&self, path: String, line: u64) -> Folder {
        Folder {
            path,
            place: self.place(line),
        }
    }
}
