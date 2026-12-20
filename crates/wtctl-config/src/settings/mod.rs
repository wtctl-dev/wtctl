mod generator;
mod shape;

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_saphyr::{
    DuplicateKeyPolicy, MessageFormatter, NonFiniteFloatPolicy, Spanned, UserMessageFormatter,
};
use wtctl_model::Id;

use crate::{Namespace, Problem, Value};
use generator::generator;
use shape::Shape;

/// What the configs of a project say, as far as they keep to the rules. It
/// starts with the root config, and takes the included ones one by one.
#[derive(Default)]
pub(crate) struct Project {
    /// The files, in the order they were read in.
    pub(crate) files: Vec<String>,
    pub(crate) id: Option<Id>,
    pub(crate) base_branch: Option<String>,
    /// Without this, nobody knows whether the root config names a base branch.
    pub(crate) is_base_branch_known: bool,
    pub(crate) namespaces: BTreeMap<String, Namespace>,
    /// The folders whose configs are to be added, if the root config has a list
    /// of them.
    pub(crate) include: Option<Vec<Folder>>,
    /// The rules that are broken.
    pub(crate) problems: Vec<Problem>,
    /// The settings and the names of ranges that wtctl does not know.
    pub(crate) unknown: Vec<Problem>,
    /// The folders of the namespaces in the root config.
    pub(crate) folders: Vec<Folder>,
    /// The file that declares each namespace.
    declared: HashMap<String, String>,
}

/// A folder, and where a config names it.
#[derive(Clone)]
pub(crate) struct Folder {
    pub(crate) path: String,
    file: String,
    line: u64,
    key: String,
}

impl Folder {
    pub(crate) fn problem(&self, message: String) -> Problem {
        Problem {
            file: self.file.clone(),
            line: Some(self.line),
            key: Some(self.key.clone()),
            message,
        }
    }
}

/// What is to be said about one file.
struct Report {
    file: String,
    /// The setting that is being read, after those it is in.
    keys: Vec<String>,
    /// What to say when the next thing is of the wrong kind.
    wrong_kind: &'static str,
    /// The shape of what is about to be read.
    shape: Shape,
    /// It is here and not in the section, because it is still of use when the
    /// reading cannot go on to the end.
    base_branch: Option<String>,
    problems: Vec<Problem>,
    unknown: Vec<Problem>,
    /// The folder of each namespace, with the name of the namespace.
    folders: Vec<(String, Folder)>,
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

    /// A problem of a setting at the top level that was read before.
    fn broken_at(&mut self, key: &str, line: u64, message: &str) {
        self.keys = vec![key.to_owned()];
        self.broken(line, message);
        self.keys.clear();
    }

    fn has_problem_with_base_branch(&self) -> bool {
        let mut keys = self.problems.iter().map(|problem| &problem.key);
        keys.any(|key| key.as_deref() == Some("base_branch"))
    }

    /// Something that is not there has no line.
    fn missing(&mut self, message: &str) {
        let problem = self.at(None, message);
        self.problems.push(problem);
    }

    fn folder(&self, path: String, line: u64) -> Folder {
        Folder {
            path,
            file: self.file.clone(),
            line,
            key: self.keys.join("."),
        }
    }
}

impl Project {
    pub(crate) fn from_root(file: &str, text: &str) -> Self {
        let (root, mut report) = parse::<Root>(file, text);
        let is_base_branch_known = report.base_branch.is_some()
            || (root.is_some() && !report.has_problem_with_base_branch());
        if let Some(root) = &root {
            root.check(&mut report);
        }
        let mut root = root.unwrap_or_default();
        let mut declared = HashMap::new();
        if let Some((_, Some(name))) = root.namespace {
            declared.insert(name.clone(), file.to_owned());
            let namespace = Namespace {
                path: ".".to_owned(),
                variables: root.variables.map_or_default(|(_, v)| v),
            };
            root.namespaces.insert(name, namespace);
        }
        Self {
            files: vec![file.to_owned()],
            id: root.id,
            base_branch: report.base_branch,
            is_base_branch_known,
            namespaces: root.namespaces,
            include: root.include.map(|(_, i)| i.folders),
            problems: report.problems,
            unknown: report.unknown,
            folders: report.folders.into_iter().map(|(_, f)| f).collect(),
            declared,
        }
    }

    /// A project whose root config could not be read at all.
    pub(crate) fn without_text(problem: Problem) -> Self {
        let mut project = Self::default();
        project.add_without_text(problem);
        project
    }

    pub(crate) fn add_without_text(&mut self, problem: Problem) {
        self.files.push(problem.file.clone());
        self.problems.push(problem);
    }

    /// Adds the config of an included folder.
    pub(crate) fn add(&mut self, folder: &Folder, file: &str, text: &str) {
        let (included, mut report) = parse::<Included>(file, text);
        if let Some(included) = included {
            match included.namespace {
                None => report.missing("it has no `namespace`, the name of the app"),
                Some((_, None)) => {}
                Some((line, Some(name))) => {
                    if let Some(other) = self.declared.get(&name) {
                        let message = format!("`{name}` is declared in {other} already");
                        report.broken_at("namespace", line, &message);
                    } else {
                        self.declared.insert(name.clone(), file.to_owned());
                        let namespace = Namespace {
                            path: folder.path.clone(),
                            variables: included.variables,
                        };
                        self.namespaces.insert(name, namespace);
                    }
                }
            }
        }
        self.files.push(file.to_owned());
        self.problems.append(&mut report.problems);
        self.unknown.append(&mut report.unknown);
    }
}

/// Reads one file. Nothing is returned when the reading could not go on to the
/// end.
fn parse<S: Section + Default>(file: &str, text: &str) -> (Option<S>, Report) {
    let mut report = Report {
        file: file.to_owned(),
        keys: Vec::new(),
        wrong_kind: "",
        shape: Shape::default(),
        base_branch: None,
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
    // the wrong kind. It also finds out which settings hold settings. The parser
    // has to be asked for a text or for settings, and when it is asked for
    // whatever is there, `1.10` becomes a number.
    let checked = serde_saphyr::from_str_with_options::<Shape>(text, options.clone())
        .map(|shape| report.shape = shape);
    let read = serde_saphyr::with_deserializer_from_str_with_options(text, options, |yaml| {
        let section = S::default();
        let report = &mut report;
        Reading { section, report }.deserialize(yaml)
    });
    // One of two is still a guess.
    if report.has_problem_with_base_branch() {
        report.base_branch = None;
    }
    let section = match (checked, read) {
        (Err(error), _) => {
            let message = UserMessageFormatter.format_message(error.without_snippet());
            report.keys.clear();
            let message = format!("this is not valid YAML: {message}");
            let problem = report.at(line_of(&error), message);
            report.unknown.clear();
            report.problems = vec![problem];
            None
        }
        (Ok(()), Ok(section)) => Some(section),
        (Ok(()), Err(error)) => {
            let problem = report.at(line_of(&error), report.wrong_kind);
            report.problems.push(problem);
            None
        }
    };
    (section, report)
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

/// The root config. The settings that only one of its two forms has come with
/// their lines, because which form it is may show only at the end.
#[derive(Default)]
struct Root {
    has_project: bool,
    id: Option<Id>,
    namespaces_at: Option<u64>,
    namespaces: BTreeMap<String, Namespace>,
    include: Option<(u64, Include)>,
    namespace: Option<(u64, Option<String>)>,
    variables: Option<(u64, BTreeMap<String, Value>)>,
}

#[derive(Default)]
struct Include {
    is_empty: bool,
    folders: Vec<Folder>,
}

impl Root {
    /// Checks the rules that concern several settings.
    fn check(&self, report: &mut Report) {
        if !self.has_project {
            report.missing("it has no `project`, the ID of the project");
        }
        let namespace = self.namespace.as_ref().map(|(line, _)| *line);
        let variables = self.variables.as_ref().map(|(line, _)| *line);

        let Some((line, include)) = &self.include else {
            if self.namespaces_at.is_none() {
                report.missing(NO_NAMESPACE);
            }
            for (key, line) in [("namespace", namespace), ("variables", variables)] {
                if let Some(line) = line {
                    let message = "it does not belong at the top level of a config without \
                        `include`; put it into `namespaces`";
                    report.broken_at(key, line, message);
                }
            }
            return;
        };
        if let Some(line) = self.namespaces_at {
            let message = "it does not go together with `include`; move each namespace into a \
                config in its folder, or remove `include`";
            report.broken_at("namespaces", line, message);
        } else if include.is_empty && namespace.is_none() {
            let message = "it holds no folder, and the config has no `namespace` either, but a \
                project needs at least one";
            report.broken_at("include", *line, message);
        }
        if let (Some(line), None) = (variables, namespace) {
            let message = "they belong to no namespace; add `namespace`, the name of the app at \
                the root, or move them into the config of an app";
            report.broken_at("variables", line, message);
        }
    }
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
                    self.id = Id::parse(&project);
                    if self.id.is_none() {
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
                report.base_branch = text(values, report)?.filter(|name| !name.is_empty());
                if report.base_branch.is_none() {
                    report.broken(line, "it has no value, the name of a branch");
                }
            }
            "namespaces" => {
                self.namespaces_at = Some(line);
                self.namespaces = section(Namespaces::default(), values, report)?.by_name;
                if self.namespaces.is_empty() {
                    report.broken(line, NO_NAMESPACE);
                }
            }
            "include" => self.include = Some((line, include(values, report)?)),
            "namespace" => self.namespace = Some((line, namespace_name(line, values, report)?)),
            "variables" => {
                let variables = section(Variables::default(), values, report)?;
                self.variables = Some((line, variables.by_name));
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

/// The config of an app, in the folder of the app.
#[derive(Default)]
struct Included {
    namespace: Option<(u64, Option<String>)>,
    variables: BTreeMap<String, Value>,
}

impl Section for Included {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "namespace" => self.namespace = Some((line, namespace_name(line, values, report)?)),
            "variables" => {
                self.variables = section(Variables::default(), values, report)?.by_name;
            }
            "project" | "base_branch" | "include" => {
                report.broken(line, "it belongs in the root config only");
                ignore(values)?;
            }
            "namespaces" => {
                let message = "a config that is included describes one namespace; \
                    give its name as `namespace`";
                report.broken(line, message);
                ignore(values)?;
            }
            "path" => {
                let message = "the folder of the namespace is the one this file is in; remove it";
                report.broken(line, message);
                ignore(values)?;
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

fn include<'de, A: MapAccess<'de>>(
    values: &mut A,
    report: &mut Report,
) -> Result<Include, A::Error> {
    report.wrong_kind = "it must be a list of folders";
    let written: Option<Vec<Spanned<Option<String>>>> = values.next_value()?;
    let written = written.unwrap_or_default();
    let mut folders: Vec<Folder> = Vec::new();
    for entry in &written {
        let line = entry.referenced.line();
        match folder(entry.value.as_deref().unwrap_or_default()) {
            Ok(path) if path == "." => report.broken(
                line,
                "the config of the root is this one; describe an app at the root with `namespace`",
            ),
            Ok(path) => {
                if let Some(other) = folders.iter().find(|f| f.path == path) {
                    let message = format!("`{path}` is there twice, first on line {}", other.line);
                    report.broken(line, message);
                } else {
                    folders.push(report.folder(path, line));
                }
            }
            Err(reason) => report.broken(line, reason),
        }
    }
    Ok(Include {
        is_empty: written.is_empty(),
        folders,
    })
}

/// Takes the name of a namespace that is the value of a setting.
fn namespace_name<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<Option<String>, A::Error> {
    let name = text(values, report)?;
    match &name {
        Some(name) => check_namespace_name(name, line, report),
        None => report.broken(line, "it has no value, the name of the app"),
    }
    Ok(name)
}

fn check_namespace_name(name: &str, line: u64, report: &mut Report) {
    if !is_namespace_name(name) {
        report.broken(
            line,
            "the name of a namespace holds only lower-case letters, digits and hyphens, \
             starts with a letter, and is at most 32 characters long",
        );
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
        check_namespace_name(key, line, report);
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
                            let mut others = report.folders.iter();
                            if let Some((other, _)) = others.find(|(_, f)| f.path == path) {
                                let message =
                                    format!("`{path}` is the folder of `{other}` already");
                                report.broken(line, message);
                            }
                            let folder = report.folder(path.clone(), line);
                            report.folders.push((self.name.clone(), folder));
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
    by_name: BTreeMap<String, Value>,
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
        if report.shape.0.is_some() {
            if let Some(generator) = generator(line, values, report)? {
                let value = Value::Generated(generator);
                self.by_name.insert(key.to_owned(), value);
            }
            return Ok(());
        }
        report.wrong_kind = "it must be a single text, number or boolean, or a generator, such as \
            `{generate: port}`";
        if let Some(value) = values.next_value::<Option<String>>()? {
            if value.contains('\0') {
                report.broken(
                    line,
                    "it holds a NUL character, which no environment variable can",
                );
            }
            self.by_name.insert(key.to_owned(), Value::Text(value));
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
        let mut shapes = std::mem::take(&mut report.shape).0.into_iter().flatten();
        loop {
            report.wrong_kind = "the name of a setting must be a text";
            let Some(key) = values.next_key::<Spanned<String>>()? else {
                return Ok(section);
            };
            let line = key.referenced.line();
            report.shape = shapes.next().unwrap_or_default();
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
