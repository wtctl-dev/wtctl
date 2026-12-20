use std::collections::{BTreeMap, HashMap};
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_saphyr::{
    DuplicateKeyPolicy, MessageFormatter, NonFiniteFloatPolicy, Spanned, UserMessageFormatter,
};
use wtctl_model::Id;

use crate::{Namespace, Problem};

/// What the text of a config says, as far as it keeps to the rules.
#[derive(Default)]
pub(crate) struct Settings {
    pub(crate) project: Option<Id>,
    pub(crate) namespaces: BTreeMap<String, Namespace>,
}

/// What is to be said about the text of a config.
pub(crate) struct Report {
    file: String,
    /// The setting that is being read, after those it is in.
    keys: Vec<String>,
    /// What to say when the next thing is of the wrong kind.
    wrong_kind: &'static str,
    /// The rules that are broken.
    pub(crate) problems: Vec<Problem>,
    /// The settings that wtctl does not know.
    pub(crate) unknown: Vec<Problem>,
    pub(crate) folders: Vec<Folder>,
}

/// The folder of a namespace, and where the config names it.
pub(crate) struct Folder {
    namespace: String,
    pub(crate) path: String,
    line: u64,
}

impl Folder {
    pub(crate) fn problem(&self, file: &str, message: String) -> Problem {
        Problem {
            file: file.to_owned(),
            line: Some(self.line),
            key: Some(format!("namespaces.{}.path", self.namespace)),
            message,
        }
    }
}

impl Report {
    fn at(&self, line: Option<u64>, message: impl Into<String>) -> Problem {
        Problem {
            file: self.file.clone(),
            line,
            key: (!self.keys.is_empty()).then(|| self.keys.join(".")),
            message: message.into(),
        }
    }

    fn broken(&mut self, line: u64, message: impl Into<String>) {
        let problem = self.at(Some(line), message);
        self.problems.push(problem);
    }
}

pub(crate) fn read(file: &str, text: &str) -> (Settings, Report) {
    let mut report = Report {
        file: file.to_owned(),
        keys: Vec::new(),
        wrong_kind: "",
        problems: Vec::new(),
        unknown: Vec::new(),
        folders: Vec::new(),
    };
    let options = serde_saphyr::options! {
        // Names that are there twice are found here, and not by the parser,
        // which would stop at the first one.
        duplicate_keys: DuplicateKeyPolicy::PassThrough,
        // The parser takes the hash `1234e567` for a number that is too large,
        // also where the number is not asked for.
        non_finite_float_policy: NonFiniteFloatPolicy::PassThrough,
    };

    // Without this, nothing would tell text that is not YAML from a setting of
    // the wrong kind.
    let checked = serde_saphyr::from_str_with_options::<IgnoredAny>(text, options.clone());
    if let Err(error) = checked {
        let message = UserMessageFormatter.format_message(error.without_snippet());
        let problem = report.at(
            line_of(&error),
            format!("this is not valid YAML: {message}"),
        );
        report.problems.push(problem);
        return (Settings::default(), report);
    }

    let read = serde_saphyr::with_deserializer_from_str_with_options(text, options, |yaml| {
        let section = Root::default();
        let report = &mut report;
        Reading { section, report }.deserialize(yaml)
    });
    match read {
        Ok(root) => {
            if !root.has_project {
                let problem = report.at(None, "it has no `project`, the ID of the project");
                report.problems.push(problem);
            }
            if !root.has_namespaces {
                let problem = report.at(None, NO_NAMESPACE);
                report.problems.push(problem);
            }
            (root.settings, report)
        }
        Err(error) => {
            let problem = report.at(line_of(&error), report.wrong_kind);
            report.problems.push(problem);
            (Settings::default(), report)
        }
    }
}

fn line_of(error: &serde_saphyr::Error) -> Option<u64> {
    error.location().map(|location| location.line())
}

const NO_NAMESPACE: &str = "it has no namespace, and needs one for each app; \
    for a single app, add `namespaces: {app: {path: .}}`";

/// A part of the config that holds settings by name.
trait Section {
    /// Takes the value of the setting `key` out of `values`.
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error>;
}

#[derive(Default)]
struct Root {
    settings: Settings,
    has_project: bool,
    has_namespaces: bool,
}

impl Section for Root {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "project" => {
                if let Some(project) = text(values, report)? {
                    self.has_project = true;
                    self.settings.project = Id::parse(&project);
                    if self.settings.project.is_none() {
                        report.broken(
                            line,
                            format!(
                                "{project:?} is not a project ID, which is eight lower-case \
                                 letters and digits, and starts with a letter"
                            ),
                        );
                    }
                }
            }
            "base_branch" => {
                if text(values, report)?.is_none_or(|name| name.is_empty()) {
                    report.broken(line, "it has no value, the name of a branch");
                }
            }
            "namespaces" => {
                self.has_namespaces = true;
                let namespaces = section(Namespaces::default(), values, report)?;
                if namespaces.by_name.is_empty() {
                    report.broken(line, NO_NAMESPACE);
                }
                self.settings.namespaces = namespaces.by_name;
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

#[derive(Default)]
struct Namespaces {
    by_name: BTreeMap<String, Namespace>,
}

impl Section for Namespaces {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        if !is_namespace_name(key) {
            report.broken(
                line,
                "the name of a namespace holds only lower-case letters, digits and hyphens, \
                 starts with a letter, and is at most 32 characters long",
            );
        }
        let start = OneNamespace {
            name: key.to_owned(),
            has_path: false,
            content: Namespace::default(),
        };
        let namespace = section(start, values, report)?;
        if !namespace.has_path {
            report.broken(
                line,
                "it has no `path`, the folder of the app; `.` is the root of the worktree",
            );
        }
        self.by_name.insert(namespace.name, namespace.content);
        Ok(())
    }
}

struct OneNamespace {
    name: String,
    has_path: bool,
    content: Namespace,
}

impl Section for OneNamespace {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "path" => {
                if let Some(written) = text(values, report)? {
                    self.has_path = true;
                    match folder(&written) {
                        Ok(path) => {
                            let same = report.folders.iter().find(|f| f.path == path);
                            if let Some(other) = same {
                                let other = &other.namespace;
                                let message =
                                    format!("`{path}` is the folder of `{other}` already");
                                report.broken(line, message);
                            }
                            report.folders.push(Folder {
                                namespace: self.name.clone(),
                                path: path.clone(),
                                line,
                            });
                            self.content.path = path;
                        }
                        Err(reason) => report.broken(line, reason),
                    }
                }
            }
            "variables" => {
                self.content.variables = section(Variables::default(), values, report)?.by_name;
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

#[derive(Default)]
struct Variables {
    by_name: BTreeMap<String, String>,
}

impl Section for Variables {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        if !is_variable_name(key) {
            report.broken(
                line,
                "the name of a variable holds only letters, digits and underscores, and does \
                 not start with a digit",
            );
        } else if key.starts_with("WTCTL_") {
            report.broken(line, "names that start with `WTCTL_` are kept for wtctl");
        }
        if let Some(value) = text(values, report)? {
            if value.contains('\0') {
                report.broken(
                    line,
                    "it holds a NUL character, which no environment variable can",
                );
            }
            self.by_name.insert(key.to_owned(), value);
        } else {
            report.broken(line, "it has no value; write `\"\"` for an empty one");
        }
        Ok(())
    }
}

// Namespaces become part of the names of databases and containers. Some of
// those ignore case, and Postgres cuts a name at 63 bytes.
fn is_namespace_name(name: &str) -> bool {
    name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_variable_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Brings the folder of a namespace into its one form: `./apps/web/` becomes
/// `apps/web`.
fn folder(written: &str) -> Result<String, String> {
    if written.is_empty() {
        return Err("it is empty; `.` is the root of the worktree".to_owned());
    }
    if written.starts_with('/') {
        return Err(format!(
            "`{written}` is absolute; write it relative to the root of the worktree"
        ));
    }
    let parts: Vec<_> = written
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(format!(
            "`{written}` holds `..`; write it relative to the root of the worktree"
        ));
    }
    Ok(if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    })
}

/// Takes a single text out of `values`, as it is written.
fn text<'de, A: MapAccess<'de>>(
    values: &mut A,
    report: &mut Report,
) -> Result<Option<String>, A::Error> {
    report.wrong_kind = "it must be a single text, number or boolean";
    values.next_value()
}

fn section<'de, S: Section, A: MapAccess<'de>>(
    section: S,
    values: &mut A,
    report: &mut Report,
) -> Result<S, A::Error> {
    values.next_value_seed(Reading { section, report })
}

fn ignore<'de, A: MapAccess<'de>>(values: &mut A) -> Result<(), A::Error> {
    values.next_value::<IgnoredAny>().map(drop)
}

fn unknown<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<(), A::Error> {
    let problem = report.at(Some(line), "there is no such setting");
    report.unknown.push(problem);
    ignore(values)
}

/// Reads a section to its end, also when it breaks a rule. A setting of the
/// wrong kind ends the reading, and `keys` of the report then still names it.
struct Reading<'r, S> {
    section: S,
    report: &'r mut Report,
}

impl<'de, S: Section> DeserializeSeed<'de> for Reading<'_, S> {
    type Value = S;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<S, D::Error> {
        self.report.wrong_kind = "it must hold settings, each with a name";
        deserializer.deserialize_option(self)
    }
}

impl<'de, S: Section> Visitor<'de> for Reading<'_, S> {
    type Value = S;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("settings by name")
    }

    fn visit_none<E>(self) -> Result<S, E> {
        Ok(self.section)
    }

    fn visit_unit<E>(self) -> Result<S, E> {
        Ok(self.section)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<S, D::Error> {
        deserializer.deserialize_map(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut values: A) -> Result<S, A::Error> {
        let Self {
            mut section,
            report,
        } = self;
        let mut lines = HashMap::new();
        loop {
            report.wrong_kind = "the name of a setting must be a text";
            let Some(key) = values.next_key::<Spanned<String>>()? else {
                return Ok(section);
            };
            let line = key.referenced.line();
            let key = key.value;
            report.keys.push(key.clone());
            if let Some(first) = lines.get(&key) {
                report.broken(line, format!("it is there twice, first on line {first}"));
                ignore(&mut values)?;
            } else {
                section.set(&key, line, &mut values, report)?;
                lines.insert(key, line);
            }
            report.keys.pop();
        }
    }
}
