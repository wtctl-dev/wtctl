use std::collections::BTreeMap;

use wtctl_model::{Setting, SettingContent, SettingPath, SettingProblem, SettingText};

use super::psql::Login;
use crate::{Failure, Values};

/// What the config says of the server. Whatever is left out is up to `psql`.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    host: Option<Written>,
    port: Option<Written>,
    user: Option<Written>,
    pub(super) has_password: bool,
}

/// A text of the settings.
#[derive(Debug)]
enum Written {
    Here(String),
    /// The values have it, once it is filled in.
    InValues(SettingPath),
}

impl Settings {
    pub(super) fn parse(written: &Setting) -> Result<Self, Vec<SettingProblem>> {
        let mut settings = Self::default();
        let mut problems = Vec::new();
        let start = SettingPath::default();
        for (key, setting) in entries(written, &start, &mut problems) {
            let path = start.key(key);
            if key == "server" {
                for (key, setting) in entries(setting, &path, &mut problems) {
                    if let Err(problem) = settings.set(key, setting, path.key(key)) {
                        problems.push(problem);
                    }
                }
            } else {
                problems.push(problem(path, setting, "there is no such setting"));
            }
        }
        if problems.is_empty() {
            Ok(settings)
        } else {
            Err(problems)
        }
    }

    /// Takes over a setting of the server.
    fn set(
        &mut self,
        key: &str,
        setting: &Setting,
        path: SettingPath,
    ) -> Result<(), SettingProblem> {
        if !["host", "port", "user", "password"].contains(&key) {
            return Err(problem(path, setting, "there is no such setting"));
        }
        let written = match &setting.content {
            // It is there without a value.
            SettingContent::Text(SettingText::Plain(text)) if text.is_empty() => return Ok(()),
            SettingContent::Text(SettingText::Plain(text)) => Written::Here(text.clone()),
            SettingContent::Text(SettingText::Named | SettingText::Open) => {
                Written::InValues(path.clone())
            }
            SettingContent::List(_) | SettingContent::Map(_) => {
                return Err(problem(path, setting, "it must be a text"));
            }
        };
        match key {
            "host" => self.host = Some(written),
            "port" => {
                if let Written::Here(text) = &written
                    && port(text).is_none()
                {
                    return Err(problem(path, setting, NO_PORT));
                }
                self.port = Some(written);
            }
            "user" => self.user = Some(written),
            _ => self.has_password = true,
        }
        Ok(())
    }

    /// How `psql` gets to the server.
    pub(super) fn login<'a>(&'a self, values: &'a Values) -> Result<Login<'a>, Failure> {
        let text = |written: &'a Option<Written>| match written {
            Some(written) => written.text(values).map(Some),
            None => Ok(None),
        };
        let port = match text(&self.port)? {
            None | Some("") => None,
            Some(text) => {
                let known = port(text);
                Some(known.ok_or_else(|| Failure::new(format!("its `server.port`: {NO_PORT}")))?)
            }
        };
        Ok(Login {
            host: text(&self.host)?,
            port,
            user: text(&self.user)?,
            password: password_of_server(self.has_password, values)?,
        })
    }
}

impl Written {
    fn text<'a>(&'a self, values: &'a Values) -> Result<&'a str, Failure> {
        match self {
            Self::Here(text) => Ok(text),
            Self::InValues(path) => values.setting(path),
        }
    }
}

/// Where the password for the server is.
pub(super) fn password_path() -> SettingPath {
    SettingPath::default().key("server").key("password")
}

/// The password for the server, when the settings have one.
pub(super) fn password_of_server(is_set: bool, values: &Values) -> Result<Option<&str>, Failure> {
    if is_set {
        values.setting(&password_path()).map(Some)
    } else {
        Ok(None)
    }
}

const NO_PORT: &str = "it must be a number from 1 to 65535";

fn port(text: &str) -> Option<u16> {
    // Rust would accept a plus sign too.
    let is_number = text.bytes().all(|b| b.is_ascii_digit());
    text.parse().ok().filter(|port| is_number && *port != 0)
}

/// The settings that are in `setting`. There are none when it is there without a value.
fn entries<'a>(
    setting: &'a Setting,
    path: &SettingPath,
    problems: &mut Vec<SettingProblem>,
) -> impl Iterator<Item = (&'a String, &'a Setting)> + use<'a> {
    let map: Option<&BTreeMap<_, _>> = match &setting.content {
        SettingContent::Map(settings) => Some(settings),
        SettingContent::Text(SettingText::Plain(text)) if text.is_empty() => None,
        SettingContent::Text(_) | SettingContent::List(_) => {
            problems.push(problem(
                path.clone(),
                setting,
                "it must hold settings by name",
            ));
            None
        }
    };
    map.into_iter().flatten()
}

fn problem(path: SettingPath, setting: &Setting, message: &str) -> SettingProblem {
    SettingProblem {
        path,
        line: setting.line,
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The settings as the config crate hands them over before anything is filled in.
    fn setting(written: &Value) -> Setting {
        let content = match written {
            Value::Object(map) => {
                let map = map.iter().filter(|(key, _)| *key != "kind");
                SettingContent::Map(map.map(|(k, v)| (k.clone(), setting(v))).collect())
            }
            Value::Array(items) => SettingContent::List(items.iter().map(setting).collect()),
            Value::String(text) if text.contains("${") => SettingContent::Text(SettingText::Open),
            Value::String(text) => SettingContent::Text(SettingText::Plain(text.clone())),
            Value::Null => SettingContent::Text(SettingText::Plain(String::new())),
            other => SettingContent::Text(SettingText::Plain(other.to_string())),
        };
        Setting { line: 1, content }
    }

    fn schema() -> Value {
        serde_json::from_str(include_str!("schema.json")).unwrap()
    }

    #[test]
    fn the_code_and_the_schema_accept_the_same_settings() {
        let validator = jsonschema::draft7::new(&schema()).unwrap();
        for (settings, problems) in [
            (json!({}), [].as_slice()),
            (json!({"server": null}), &[]),
            (json!({"server": {"port": 5433}}), &[]),
            (json!({"server": {"port": "5433", "host": null}}), &[]),
            (json!({"server": {"port": "${shell.DB_PORT}"}}), &[]),
            (
                json!({"server": {"host": "db", "user": "me", "password": "${vault.PG}"}}),
                &[],
            ),
            (
                json!({"server": {"prot": 5433}}),
                &["server.prot: there is no such setting"],
            ),
            (json!({"port": 5433}), &["port: there is no such setting"]),
            (
                json!({"server": "localhost"}),
                &["server: it must hold settings by name"],
            ),
            (
                json!({"server": {"host": ["a"], "port": 65536}}),
                &[
                    "server.host: it must be a text",
                    "server.port: it must be a number from 1 to 65535",
                ],
            ),
            (
                json!({"server": {"port": 0}}),
                &["server.port: it must be a number from 1 to 65535"],
            ),
            (
                json!({"server": {"port": "+1"}}),
                &["server.port: it must be a number from 1 to 65535"],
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
        let server = &schema["properties"]["server"];
        let servers = server["examples"].as_array().unwrap().iter();
        let one = server["properties"].as_object().unwrap().iter();
        let one = one.flat_map(|(name, setting)| {
            let examples = setting["examples"].as_array().unwrap().iter();
            examples.map(move |example| json!({ name: example }))
        });
        let whole = schema["examples"].as_array().unwrap().iter().cloned();
        let servers = servers.cloned().chain(one);
        for example in whole.chain(servers.map(|server| json!({ "server": server }))) {
            assert!(validator.is_valid(&example), "{example}");
            Settings::parse(&setting(&example)).unwrap();
        }
    }

    #[test]
    fn a_port_is_checked_once_it_is_filled_in() {
        let written = setting(&json!({"server": {"port": "${shell.DB_PORT}"}}));
        let settings = Settings::parse(&written).unwrap();
        let path = SettingPath::default().key("server").key("port");
        for (text, port) in [("5433", Some(Some(5433))), ("", Some(None)), ("db", None)] {
            let mut values = Values::default();
            let text = Some(text.to_owned().into());
            values.settings.insert(path.clone(), text);
            let login = settings.login(&values);
            assert_eq!(login.ok().map(|login| login.port), port);
        }
    }
}
