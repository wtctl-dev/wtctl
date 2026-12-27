use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wtctl_model::{
    Setting, SettingContent, SettingPath, SettingProblem, SettingText, is_resource_name,
    is_variable_name,
};

use crate::written::{NO_PORT, Written, entries, port, problem};
use crate::{Failure, Values};

/// What the config says of the services. A record holds it as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Settings {
    file: Written,
    /// Without any, those start that Compose would start.
    services: Vec<Written>,
    ports: BTreeMap<String, WrittenPort>,
    environment: BTreeMap<String, Written>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct WrittenPort {
    service: Written,
    port: Written,
}

/// A port inside a container that the config gives a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NamedPort<'a> {
    pub(super) name: &'a str,
    pub(super) service: &'a str,
    pub(super) port: u16,
}

const EMPTY: &str = "it is empty";
const ABSOLUTE: &str = "it must start at the folder of the app, and not at `/`";

impl Settings {
    pub(super) fn parse(written: &Setting) -> Result<Self, Vec<SettingProblem>> {
        let mut problems = Vec::new();
        let start = SettingPath::default();
        let mut file = None;
        let mut services = Vec::new();
        let mut ports = BTreeMap::new();
        let mut environment = BTreeMap::new();
        for (key, setting) in entries(written, &start, &mut problems) {
            let path = start.key(key);
            match key.as_str() {
                "file" => file = Some(parse_file(setting, path)),
                "services" => services = parse_services(setting, &path, &mut problems),
                "ports" => ports = parse_ports(setting, &path, &mut problems),
                "environment" => {
                    environment = parse_environment(setting, &path, &mut problems);
                }
                _ => problems.push(problem(path, setting, "there is no such setting")),
            }
        }
        let missing = || {
            let path = start.key("file");
            Err(problem(
                path,
                written,
                "it is missing, and names the Compose file",
            ))
        };
        match file.unwrap_or_else(missing) {
            Ok(file) if problems.is_empty() => Ok(Self {
                file,
                services,
                ports,
                environment,
            }),
            Ok(_) => Err(problems),
            Err(problem) => {
                problems.push(problem);
                Err(problems)
            }
        }
    }

    /// The Compose file, when `folder` is that of the namespace.
    pub(super) fn file(&self, values: &Values, folder: &Path) -> Result<PathBuf, Failure> {
        let file = self.file.text(values)?;
        match problem_of_file(file) {
            None => Ok(folder.join(file)),
            Some(message) => Err(Failure::new(format!("its `file`: {message}"))),
        }
    }

    pub(super) fn services<'a>(&'a self, values: &'a Values) -> Result<Vec<&'a str>, Failure> {
        let services = self.services.iter();
        services.map(|service| service.text(values)).collect()
    }

    /// The names of the ports, which are known without the values.
    pub(super) fn port_names(&self) -> impl Iterator<Item = &str> {
        self.ports.keys().map(String::as_str)
    }

    pub(super) fn ports<'a>(&'a self, values: &'a Values) -> Result<Vec<NamedPort<'a>>, Failure> {
        let ports = self.ports.iter().map(|(name, written)| {
            let port = port(written.port.text(values)?);
            Ok(NamedPort {
                name,
                service: written.service.text(values)?,
                port: port
                    .ok_or_else(|| Failure::new(format!("its `ports.{name}.port`: {NO_PORT}")))?,
            })
        });
        ports.collect()
    }

    pub(super) fn environment<'a>(
        &'a self,
        values: &'a Values,
    ) -> Result<Vec<(&'a str, &'a str)>, Failure> {
        let environment = self.environment.iter();
        environment
            .map(|(name, written)| Ok((name.as_str(), written.text(values)?)))
            .collect()
    }
}

/// Whether the setting is a value for a variable of the Compose file.
pub(super) fn is_of_environment(setting: &SettingPath) -> bool {
    setting.as_str().starts_with("environment.")
}

fn problem_of_file(file: &str) -> Option<&'static str> {
    if file.is_empty() {
        Some(EMPTY)
    } else if file.starts_with('/') || Path::new(file).is_absolute() {
        Some(ABSOLUTE)
    } else {
        None
    }
}

fn parse_file(setting: &Setting, path: SettingPath) -> Result<Written, SettingProblem> {
    let file = Written::read(setting, &path)?;
    match file.here().and_then(problem_of_file) {
        None => Ok(file),
        Some(message) => Err(problem(path, setting, message)),
    }
}

/// A text that names something, so that it cannot be empty.
fn parse_name(setting: &Setting, path: SettingPath) -> Result<Written, SettingProblem> {
    let name = Written::read(setting, &path)?;
    if name.here().is_some_and(str::is_empty) {
        return Err(problem(path, setting, EMPTY));
    }
    Ok(name)
}

fn parse_services(
    setting: &Setting,
    path: &SettingPath,
    problems: &mut Vec<SettingProblem>,
) -> Vec<Written> {
    let items = match &setting.content {
        SettingContent::List(items) if items.is_empty() => {
            let message = "it names no service; leave it out to start all of them";
            problems.push(problem(path.clone(), setting, message));
            return Vec::new();
        }
        SettingContent::List(items) => items,
        // It is there without a value.
        SettingContent::Text(SettingText::Plain(text)) if text.is_empty() => return Vec::new(),
        SettingContent::Text(_) | SettingContent::Map(_) => {
            problems.push(problem(path.clone(), setting, "it must be a list"));
            return Vec::new();
        }
    };
    let mut services = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match parse_name(item, path.item(index)) {
            Ok(service) => services.push(service),
            Err(problem) => problems.push(problem),
        }
    }
    services
}

fn parse_ports(
    setting: &Setting,
    path: &SettingPath,
    problems: &mut Vec<SettingProblem>,
) -> BTreeMap<String, WrittenPort> {
    let mut ports = BTreeMap::new();
    for (name, setting) in entries(setting, path, problems) {
        let path = path.key(name);
        if !is_resource_name(name) {
            let message = "the name of a port holds only lower-case letters, digits and hyphens, \
                           starts with a letter, and is at most 32 characters long";
            problems.push(problem(path, setting, message));
            continue;
        }
        let known = problems.len();
        let (mut service, mut inside) = (None, None);
        for (key, setting) in entries(setting, &path, problems) {
            let path = path.key(key);
            let read = match key.as_str() {
                "service" => parse_name(setting, path).map(|read| service = Some(read)),
                "port" => parse_port(setting, path).map(|read| inside = Some(read)),
                _ => Err(problem(path, setting, "there is no such setting")),
            };
            problems.extend(read.err());
        }
        match (service, inside) {
            (Some(service), Some(port)) => {
                ports.insert(name.clone(), WrittenPort { service, port });
            }
            // One that is only broken is not missing.
            _ if problems.len() > known => {}
            _ => problems.push(problem(path, setting, "it needs both `service` and `port`")),
        }
    }
    ports
}

fn parse_port(setting: &Setting, path: SettingPath) -> Result<Written, SettingProblem> {
    let written = Written::read(setting, &path)?;
    if written.here().is_some_and(|text| port(text).is_none()) {
        return Err(problem(path, setting, NO_PORT));
    }
    Ok(written)
}

fn parse_environment(
    setting: &Setting,
    path: &SettingPath,
    problems: &mut Vec<SettingProblem>,
) -> BTreeMap<String, Written> {
    let mut environment = BTreeMap::new();
    for (name, setting) in entries(setting, path, problems) {
        let path = path.key(name);
        if !is_variable_name(name) {
            let message = "the name of a variable holds only letters, digits and underscores, and \
                           does not start with a digit";
            problems.push(problem(path, setting, message));
            continue;
        }
        match Written::read(setting, &path) {
            Ok(value) => {
                environment.insert(name.clone(), value);
            }
            Err(problem) => problems.push(problem),
        }
    }
    environment
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::written::testing::setting;

    fn schema() -> Value {
        serde_json::from_str(include_str!("schema.json")).unwrap()
    }

    #[test]
    fn the_code_and_the_schema_accept_the_same_settings() {
        let validator = jsonschema::draft7::new(&schema()).unwrap();
        let ports = |ports: Value| json!({"file": "c.yaml", "ports": ports});
        for (settings, problems) in [
            (json!({"file": "../compose.yaml"}), [].as_slice()),
            (
                json!({"file": "${shell.FILE}", "ports": null, "services": null, "environment": null}),
                &[],
            ),
            (
                ports(
                    json!({"db": {"service": "pg", "port": "${PORT}"}, "db-2": {"service": "pg", "port": "80"}}),
                ),
                &[],
            ),
            (
                json!({"file": "c.yaml", "services": ["pg", "${CACHE}"], "environment": {"_A": "", "B": 1}}),
                &[],
            ),
            (
                json!({}),
                &["file: it is missing, and names the Compose file"],
            ),
            (json!({"file": ""}), &["file: it is empty"]),
            (
                json!({"file": "/compose.yaml"}),
                &["file: it must start at the folder of the app, and not at `/`"],
            ),
            (json!({"file": ["a", "b"]}), &["file: it must be a text"]),
            (
                json!({"file": "c.yaml", "profiles": ["a"]}),
                &["profiles: there is no such setting"],
            ),
            (
                json!({"file": "c.yaml", "services": []}),
                &["services: it names no service; leave it out to start all of them"],
            ),
            (
                json!({"file": "c.yaml", "services": "pg"}),
                &["services: it must be a list"],
            ),
            (
                json!({"file": "c.yaml", "services": ["pg", ""]}),
                &["services.1: it is empty"],
            ),
            (
                ports(json!(["5432"])),
                &["ports: it must hold settings by name"],
            ),
            (
                ports(json!({"DB": {"service": "pg", "port": 1}})),
                &[
                    "ports.DB: the name of a port holds only lower-case letters, digits and \
                   hyphens, starts with a letter, and is at most 32 characters long",
                ],
            ),
            (
                ports(json!({"db": {"service": "pg"}})),
                &["ports.db: it needs both `service` and `port`"],
            ),
            (
                ports(json!({"db": {"service": "pg", "port": 0}})),
                &["ports.db.port: it must be a number from 1 to 65535"],
            ),
            (
                ports(json!({"db": {"service": "pg", "port": 1, "host": 2}})),
                &["ports.db.host: there is no such setting"],
            ),
            (
                json!({"file": "c.yaml", "environment": {"A-B": "c"}}),
                &[
                    "environment.A-B: the name of a variable holds only letters, digits and \
                   underscores, and does not start with a digit",
                ],
            ),
        ] {
            let found = Settings::parse(&setting(&settings)).err();
            let found = found.unwrap_or_default().into_iter();
            let found: Vec<_> = found.map(|problem| problem.to_string()).collect();
            assert_eq!(found, problems, "{settings}");
            assert_eq!(
                validator.is_valid(&settings),
                found.is_empty(),
                "{settings}"
            );
        }
    }

    #[test]
    fn the_examples_of_the_schema_are_right() {
        let schema = schema();
        assert!(jsonschema::draft7::meta::is_valid(&schema));
        let validator = jsonschema::draft7::new(&schema).unwrap();
        let settings = schema["properties"].as_object().unwrap().iter();
        let settings = settings.filter(|(_, setting)| **setting != json!(true));
        let one = settings.flat_map(|(name, setting)| {
            let examples = setting["examples"].as_array().unwrap().iter();
            examples.map(move |example| {
                let mut settings = json!({"file": "compose.yaml"});
                settings[name] = example.clone();
                settings
            })
        });
        let whole = schema["examples"].as_array().unwrap().iter().cloned();
        for example in whole.chain(one) {
            assert!(validator.is_valid(&example), "{example}");
            Settings::parse(&setting(&example)).unwrap();
        }
    }

    #[test]
    fn a_setting_is_checked_once_it_is_filled_in() {
        let written = setting(&json!({
            "file": "${shell.FILE}",
            "ports": {"db": {"service": "pg", "port": "${shell.PORT}"}},
        }));
        let settings = Settings::parse(&written).unwrap();
        let start = SettingPath::default();
        for (file, port, is_valid) in [
            ("c.yaml", "5432", [true, true]),
            ("/c.yaml", "db", [false, false]),
            ("", "0", [false, false]),
        ] {
            let mut values = Values::default();
            for (path, text) in [
                (start.key("file"), file),
                (start.key("ports").key("db").key("port"), port),
            ] {
                let text = Some(text.to_owned().into());
                values.settings.insert(path, text);
            }
            let found = [
                settings.file(&values, Path::new("/app")).is_ok(),
                settings.ports(&values).is_ok(),
            ];
            assert_eq!(found, is_valid, "{file} {port}");
        }
    }
}
