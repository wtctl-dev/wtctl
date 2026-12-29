//! Services that a Compose file of the project describes. Everything goes through `docker`.

mod docker;
mod project;
mod second_file;
mod settings;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wtctl_model::{
    Generator, Output, OutputName, Outputs, PortRange, Setting, SettingPath, SettingProblem,
    WantedResourceValue,
};

use crate::{Adapter, Effect, Failure, LeftBehind, Plan, Values};
use docker::{Engine, Given};
use project::{Project, Snapshot};
use second_file::{ComposeFile, Published, without_env_files};
use settings::Settings;

/// Each resource is a Compose project of its own.
pub(crate) struct Compose;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    engine: Engine,
    /// The name of the Compose project.
    project: String,
    settings: Settings,
}

/// What `up` does with the containers that are there.
#[derive(Debug, Clone, Copy)]
enum Up {
    /// It brings them in line with the files of the worktree: it builds images, replaces what has
    /// changed, and removes services that are gone.
    Apply,
    /// They stay as they are.
    Resume,
}

impl Up {
    const fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Apply => &["--build", "--remove-orphans"],
            Self::Resume => &["--no-recreate"],
        }
    }
}

impl Record {
    fn project(&self) -> Project<'_> {
        Project {
            engine: &self.engine,
            name: &self.project,
        }
    }

    /// Creates what is missing, and starts what has stopped. All volumes stay as they are.
    async fn up(&self, how: Up, values: &Values, folder: &Path) -> Result<(), Failure> {
        let project = self.project();
        let (source, second) = self.source(values, folder).await?;
        let services = self.settings.services(values)?;
        let up = ["up", "--detach", "--wait"];
        let args = [&up, how.flags(), &["--"], &services].concat();
        match source.compose(&args, &second).await {
            Ok(_) => project.require_lasting().await,
            Err(reason) => Err(project.blame(reason).await),
        }
    }

    /// Fails when the engine has no container and no volume of the project any more, and the
    /// services keep data in some. `up` would make empty ones without a word.
    async fn require_data(
        &self,
        containers: &Snapshot,
        values: &Values,
        folder: &Path,
    ) -> Result<(), Failure> {
        if !self.project().is_gone(containers).await? {
            return Ok(());
        }
        let (source, second) = self.source(values, folder).await?;
        if source.keeps_data(&second).await? {
            return Err(Failure::new(format!(
                "the engine at {} has no container and no volume of it any more",
                self.engine
            )));
        }
        Ok(())
    }

    /// The Compose file of the worktree, and the second file for this project.
    async fn source<'a>(
        &'a self,
        values: &'a Values,
        folder: &Path,
    ) -> Result<(Source<'a>, String), Failure> {
        let source = Source::new(self.project(), &self.settings, values, folder)?;
        let file = source.read().await?;

        let ports = self.settings.ports(values)?.into_iter();
        let published = ports.map(|inside| {
            let outside = values.made(&output_name(inside.name))?;
            Ok(Published { inside, outside })
        });
        let published: Vec<_> = published.collect::<Result<_, Failure>>()?;
        let second = file.second(&self.project, &published);
        Ok((source, second))
    }
}

/// The Compose file of a project, with everything that it is read with.
struct Source<'a> {
    project: Project<'a>,
    file: PathBuf,
    settings: &'a Settings,
    values: &'a Values,
    environment: Vec<(&'a str, &'a str)>,
}

impl<'a> Source<'a> {
    fn new(
        project: Project<'a>,
        settings: &'a Settings,
        values: &'a Values,
        folder: &Path,
    ) -> Result<Self, Failure> {
        Ok(Self {
            project,
            file: settings.file(values, folder)?,
            settings,
            values,
            environment: settings.environment(values)?,
        })
    }

    /// Runs a command of Compose with the file and with a second one that adds to it.
    async fn compose(&self, args: &[&str], second: &str) -> Result<String, Failure> {
        let file = self.file.to_str().ok_or_else(|| {
            Failure::new(format!("the path {} is not UTF-8", self.file.display()))
        })?;
        let args = [&["-f", file, "-f", "-"], args].concat();
        let secrets: Vec<_> = self.environment.iter().map(|(_, value)| *value).collect();
        let given = Given {
            variables: &self.environment,
            secrets: &secrets,
            input: second,
        };
        self.project.compose(&args, given).await
    }

    /// Whether a service that is started keeps data in a volume of the project. Its image can ask
    /// for one too, and when that is not there, nobody can tell.
    async fn keeps_data(&self, second: &str) -> Result<bool, Failure> {
        let services = self.settings.services(self.values)?;
        let config = ["config", "--format", "json", "--"];
        let file = self
            .parsed(&[&config, &services[..]].concat(), second)
            .await?;
        if file.has_own_volumes() {
            return Ok(true);
        }
        for (image, mounted) in file.images() {
            let volumes = self.project.engine.volumes_of_image(image).await;
            if volumes.is_none_or(|volumes| volumes.iter().any(|path| !mounted.contains(path))) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What Compose prints with these arguments, which ask for the file as JSON.
    async fn parsed(&self, args: &[&str], second: &str) -> Result<ComposeFile, Failure> {
        let printed = self.compose(args, second).await?;
        // What the parser says could repeat a secret.
        serde_json::from_str(&printed)
            .map_err(|_| Failure::new("nobody understands how Compose prints the file"))
    }

    /// Finds out what the file has. It fails when that lacks a service of the settings.
    async fn read(&self) -> Result<ComposeFile, Failure> {
        let config = ["--profile", "*", "config"];
        let services = self
            .compose(&[&config[..], &["--services"]].concat(), "{}")
            .await?;
        let second = without_env_files(services.lines());
        let args = [&config[..], &["--format", "json"]].concat();
        let file = self.parsed(&args, &second).await?;

        let ports = self.settings.ports(self.values)?.into_iter();
        let ports = ports.map(|port| (format!("ports.{}", port.name), port.service));
        let services = self.settings.services(self.values)?.into_iter();
        let services = services.map(|service| ("services".to_owned(), service));
        for (setting, service) in ports.chain(services) {
            if !file.has(service) {
                return Err(Failure::new(format!(
                    "its `{setting}` names the service `{service}`, which {} does not have",
                    self.file.display()
                )));
            }
        }
        Ok(file)
    }
}

/// How the port of this machine is called, as an output and as a value that is made.
fn output_name(port: &str) -> String {
    format!("ports.{port}")
}

impl Adapter for Compose {
    const KIND: &'static str = "compose";
    const SCHEMA: &'static str = include_str!("schema.json");
    const CAN_STOP: bool = true;
    type Settings = Settings;
    type Record = Record;

    /// Nobody can tell which values of the environment are secrets. This also makes another
    /// value one that `start` hands over, and not another resource without the data.
    fn is_secret(&self, setting: &SettingPath) -> bool {
        settings::is_of_environment(setting)
    }

    fn parse(&self, written: &Setting) -> Result<Settings, Vec<SettingProblem>> {
        Settings::parse(written)
    }

    fn output_names(&self, settings: &Settings) -> Vec<OutputName> {
        let ports = settings.port_names().map(output_name);
        let names = std::iter::once("PROJECT".to_owned()).chain(ports);
        names.map(|name| OutputName::from(name.as_str())).collect()
    }

    fn outputs(&self, record: &Record, values: &Values) -> Result<Outputs, Failure> {
        let ports = record.settings.port_names().map(|port| {
            let name = output_name(port);
            let port = values.made(&name)?.to_owned();
            Ok((name.as_str().into(), Output::Plain(port)))
        });
        let mut outputs: Outputs = ports.collect::<Result<_, Failure>>()?;
        let project = Output::Plain(record.project.clone());
        outputs.insert("PROJECT".into(), project);
        Ok(outputs)
    }

    fn describe(&self, record: &Record) -> String {
        let Record {
            engine, project, ..
        } = record;
        format!("the Compose project `{project}` on the engine at {engine}")
    }

    /// It does not look for the file, which can be copied only later.
    async fn check(&self, _: &Settings, _: &Values, _: &Path) -> Result<(), Failure> {
        docker::require_compose().await?;
        Engine::of_shell().await?.require().await
    }

    async fn plan(
        &self,
        settings: &Settings,
        values: &Values,
        name: &str,
        folder: &Path,
    ) -> Result<Plan<Record>, Failure> {
        let record = Record {
            engine: Engine::of_shell().await?,
            project: name.to_owned(),
            settings: settings.clone(),
        };
        // A mistake in the file is to be found before anything is recorded.
        let source = Source::new(record.project(), settings, values, folder)?;
        source.read().await?;

        let ports = settings.port_names().map(|port| WantedResourceValue {
            name: output_name(port),
            generator: Generator::Port {
                range: PortRange::Common,
            },
        });
        let wanted = ports.collect();
        Ok(Plan { record, wanted })
    }

    async fn create(&self, record: &Record, values: &Values, folder: &Path) -> Result<(), Failure> {
        record.up(Up::Apply, values, folder).await
    }

    async fn start(
        &self,
        record: &Record,
        values: &Values,
        folder: &Path,
    ) -> Result<Effect, Failure> {
        let project = record.project();
        let before = project.snapshot().await?;
        record.require_data(&before, values, folder).await?;
        record.up(Up::Apply, values, folder).await?;
        Ok(if project.snapshot().await? == before {
            Effect::Nothing
        } else {
            Effect::Changed
        })
    }

    async fn stop(&self, record: &Record) -> Result<(), Failure> {
        record.project().stop().await
    }

    async fn resume(&self, record: &Record, values: &Values, folder: &Path) -> Result<(), Failure> {
        let containers = record.project().snapshot().await?;
        record.require_data(&containers, values, folder).await?;
        record.up(Up::Resume, values, folder).await
    }

    async fn renew(&self, record: &Record, values: &Values, folder: &Path) -> Result<(), Failure> {
        record.up(Up::Apply, values, folder).await
    }

    async fn remove(&self, record: &Record, _: &Values) -> Result<Vec<LeftBehind>, Failure> {
        record.project().remove().await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::written::testing::setting;

    #[test]
    fn a_port_can_be_called_like_the_project() {
        let port = |port: u16| json!({"service": "a", "port": port});
        let written = json!({"file": "c.yaml", "ports": {"db": port(1), "project": port(2)}});
        let settings = Compose.parse(&setting(&written)).unwrap();
        let names = Compose.output_names(&settings);
        let expected = ["PROJECT", "ports.db", "ports.project"];
        assert_eq!(names, expected.map(OutputName::from));

        let record = Record {
            engine: serde_json::from_value(json!("unix:///run/docker.sock")).unwrap(),
            project: "wtctl_a".to_owned(),
            settings,
        };
        let mut values = Values::default();
        for (name, port) in [("ports.db", "20001"), ("ports.project", "20002")] {
            let port = Some(port.to_owned().into());
            values.made.insert(name.to_owned(), port);
        }
        let outputs = Compose.outputs(&record, &values).unwrap();
        let expected = expected.into_iter().zip(["wtctl_a", "20001", "20002"]);
        let expected = expected.map(|(name, text)| (name.into(), Output::Plain(text.to_owned())));
        assert_eq!(outputs, expected.collect());
    }
}
