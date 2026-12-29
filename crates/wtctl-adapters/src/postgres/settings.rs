use wtctl_model::{Setting, SettingPath, SettingProblem};

use super::psql::Login;
use crate::written::{NO_PORT, Written, entries, port, problem};
use crate::{Failure, Values};

/// What the config says of the server. Whatever is left out is up to `psql`.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    host: Option<Written>,
    port: Option<Written>,
    user: Option<Written>,
    pub(super) has_password: bool,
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
        let written = Written::read(setting, &path)?;
        if written.here().is_some_and(str::is_empty) {
            // It is there without a value.
            return Ok(());
        }
        match key {
            "host" => self.host = Some(written),
            "port" => {
                if written.here().is_some_and(|text| port(text).is_none()) {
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

/// Whether the setting is a part of the address of the server.
pub(super) fn is_address_of_server(setting: &SettingPath) -> bool {
    let server = SettingPath::default().key("server");
    ["host", "port"]
        .iter()
        .any(|key| *setting == server.key(key))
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
