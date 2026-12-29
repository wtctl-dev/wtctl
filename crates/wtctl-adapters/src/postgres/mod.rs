//! Databases on a Postgres server that already runs. Everything goes through `psql`.

mod psql;
mod server;
mod settings;
mod statements;

use std::path::Path;

use serde::{Deserialize, Serialize};
use wtctl_model::{
    Generator, Output, OutputName, Outputs, Setting, SettingPath, SettingProblem, TextLength,
    WantedResourceValue,
};

use crate::{Adapter, Failure, LeftBehind, Plan, Values};
use psql::Login;
use server::{MAINTENANCE, Server};
use settings::{Settings, password_of_server, password_path};

/// The value that is made for the role.
const PASSWORD: &str = "password";

/// Each resource is a database, and a role of the same name that owns it.
pub(crate) struct Postgres;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    server: Server,
    /// Whether the settings have the password for the server. If not, `psql` finds it.
    has_password: bool,
    /// That of the database and of the role.
    name: String,
}

impl Record {
    fn login<'a>(&'a self, values: &'a Values) -> Result<Login<'a>, Failure> {
        let password = password_of_server(self.has_password, values)?;
        Ok(self.server.login(password))
    }

    async fn set_role(&self, values: &Values) -> Result<(), Failure> {
        let script = statements::set_role(&self.name, values.made(PASSWORD)?);
        self.login(values)?.run(MAINTENANCE, &script).await?;
        Ok(())
    }

    /// Connects as an app does.
    async fn try_as_app(&self, values: &Values) -> Result<(), Failure> {
        let login = Login {
            host: Some(self.server.host_for_apps()),
            port: Some(self.server.port),
            user: Some(&self.name),
            password: Some(values.made(PASSWORD)?),
        };
        let tried = login.run(&self.name, &statements::try_out()).await;
        tried.map(drop).map_err(|reason| {
            Failure::new(format!(
                "an app cannot connect to it at {} as the role `{}`: {reason}",
                self.server.address_for_apps(),
                self.name
            ))
        })
    }
}

impl Adapter for Postgres {
    const KIND: &'static str = "postgres";
    const SCHEMA: &'static str = include_str!("schema.json");
    type Settings = Settings;
    type Record = Record;

    fn is_place(&self, setting: &SettingPath) -> bool {
        settings::is_address_of_server(setting)
    }

    fn is_secret(&self, setting: &SettingPath) -> bool {
        *setting == password_path()
    }

    fn parse(&self, written: &Setting) -> Result<Settings, Vec<SettingProblem>> {
        Settings::parse(written)
    }

    fn output_names(&self, _: &Settings) -> Vec<OutputName> {
        let names = ["HOST", "PORT", "NAME", "USER", "PASSWORD", "URL"];
        names.map(OutputName::from).to_vec()
    }

    fn outputs(&self, record: &Record, values: &Values) -> Result<Outputs, Failure> {
        let Record { server, name, .. } = record;
        let password = values.made(PASSWORD)?;
        // Neither the name nor the password has a character that a URL needs escaped.
        // Some libraries refuse the scheme `postgres`.
        let address = server.address_for_apps();
        let url = format!("postgresql://{name}:{password}@{address}/{name}");
        Ok(Outputs::from([
            (
                "HOST".into(),
                Output::Plain(server.host_for_apps().to_owned()),
            ),
            ("PORT".into(), Output::Plain(server.port.to_string())),
            ("NAME".into(), Output::Plain(name.clone())),
            ("USER".into(), Output::Plain(name.clone())),
            (
                "PASSWORD".into(),
                Output::Secret(password.to_owned().into()),
            ),
            ("URL".into(), Output::Secret(url.into())),
        ]))
    }

    fn describe(&self, Record { server, name, .. }: &Record) -> String {
        format!("the database and the role `{name}` on the server {server}")
    }

    async fn check(&self, settings: &Settings, values: &Values, _: &Path) -> Result<(), Failure> {
        if values.later.is_empty() {
            Server::reach(settings.login(values)?).await.map(drop)
        } else {
            psql::require().await
        }
    }

    async fn plan(
        &self,
        settings: &Settings,
        values: &Values,
        name: &str,
        _: &Path,
    ) -> Result<Plan<Record>, Failure> {
        Ok(Plan {
            record: Record {
                server: Server::reach(settings.login(values)?).await?,
                has_password: settings.has_password,
                name: name.to_owned(),
            },
            wanted: vec![WantedResourceValue {
                name: PASSWORD.to_owned(),
                generator: Generator::Text {
                    length: TextLength::default(),
                    secret: true,
                },
            }],
        })
    }

    async fn create(&self, record: &Record, values: &Values, _: &Path) -> Result<(), Failure> {
        record.set_role(values).await?;
        let script = statements::create_database(&record.name);
        record.login(values)?.run(MAINTENANCE, &script).await?;
        record.try_as_app(values).await
    }

    async fn renew(&self, record: &Record, values: &Values, _: &Path) -> Result<(), Failure> {
        record.set_role(values).await?;
        record.try_as_app(values).await
    }

    async fn remove(&self, record: &Record, values: &Values) -> Result<Vec<LeftBehind>, Failure> {
        /// Something still depends on the role.
        const IN_USE: &str = "2BP01";

        let Record { server, name, .. } = record;
        let login = record.login(values)?;
        let role_stays = |because_of| {
            vec![LeftBehind {
                part: format!("the role `{name}` on the server {server}"),
                because_of,
            }]
        };

        let script = statements::drop_database(name);
        let owned = login.run(MAINTENANCE, &script).await?.output;
        let owned: Vec<_> = owned.lines().map(|owned| format!("`{owned}`")).collect();
        if !owned.is_empty() {
            let owned = owned.join(", ");
            return Ok(role_stays(format!("the databases that it owns: {owned}")));
        }

        let dropped = login.run(MAINTENANCE, &statements::drop_role(name)).await?;
        match dropped.output.trim() {
            "00000" => Ok(Vec::new()),
            IN_USE => Ok(role_stays(format!("what it still has: {}", dropped.said))),
            _ => Err(Failure::new(format!("`psql` failed: {}", dropped.said))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_gets_an_address_that_it_can_use() {
        let mut values = Values::default();
        let password = Some("secret".to_owned().into());
        values.made.insert(PASSWORD.to_owned(), password);
        for (reached, host, in_url) in [
            ("db.local", "db.local", "db.local"),
            ("/var/run/postgresql", "localhost", "localhost"),
            ("::1", "::1", "[::1]"),
        ] {
            let record = Record {
                server: Server {
                    host: reached.to_owned(),
                    port: 5433,
                    user: "postgres".to_owned(),
                },
                has_password: false,
                name: "wtctl_a-b".to_owned(),
            };
            let outputs = Postgres.outputs(&record, &values).unwrap();
            let url = format!("postgresql://wtctl_a-b:secret@{in_url}:5433/wtctl_a-b");
            let expected = [
                ("HOST", Output::Plain(host.to_owned())),
                ("NAME", Output::Plain("wtctl_a-b".to_owned())),
                ("PASSWORD", Output::Secret("secret".to_owned().into())),
                ("PORT", Output::Plain("5433".to_owned())),
                ("URL", Output::Secret(url.into())),
                ("USER", Output::Plain("wtctl_a-b".to_owned())),
            ];
            let expected = expected.map(|(name, output)| (name.into(), output));
            assert_eq!(outputs, Outputs::from(expected));
        }
    }
}
