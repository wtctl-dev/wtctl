use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize;
use tokio::time::sleep;

use super::docker::{Engine, Given};
use super::second_file::image_name;
use crate::{Failure, LeftBehind};

/// How long a service without a health check has to go on running.
const LASTING: Duration = Duration::from_secs(2);

/// A Compose project on its engine. It is found by its name alone, without its file.
#[derive(Debug, Clone, Copy)]
pub(super) struct Project<'a> {
    pub(super) engine: &'a Engine,
    pub(super) name: &'a str,
}

/// A container of the project, as Compose lists it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Container {
    #[serde(rename = "ID")]
    id: String,
    service: String,
    state: State,
    health: Health,
    exit_code: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum State {
    Created,
    Running,
    Paused,
    Restarting,
    Exited,
    Dead,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Health {
    Unhealthy,
    #[serde(rename = "")]
    NoCheck,
    /// It is healthy or may become so.
    #[serde(other)]
    Other,
}

/// How much a container has to do with a project that does not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Trouble {
    /// It can be waiting for another one.
    NotStarted,
    /// It has done its work. Compose wants every service to go on running.
    Ended,
    Failed,
}

impl Container {
    const fn trouble(&self) -> Option<Trouble> {
        match (self.state, self.health) {
            (State::Running, Health::NoCheck | Health::Other) => None,
            (State::Exited, _) if self.exit_code == 0 => Some(Trouble::Ended),
            (State::Running, Health::Unhealthy)
            | (State::Exited | State::Restarting | State::Dead, _) => Some(Trouble::Failed),
            (State::Created | State::Paused | State::Other, _) => Some(Trouble::NotStarted),
        }
    }
}

/// The containers of a project at one moment, by their IDs.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Snapshot(BTreeMap<String, State>);

impl Project<'_> {
    pub(super) async fn compose(&self, args: &[&str], given: Given<'_>) -> Result<String, Failure> {
        // Nothing but what went wrong is to be on standard error.
        let compose = ["compose", "--ansi", "never", "--progress", "quiet"];
        let args = [&compose[..], &["-p", self.name], args].concat();
        self.engine.docker(&args, given).await
    }

    async fn containers(&self) -> Result<Vec<Container>, Failure> {
        let args = ["ps", "--all", "--format", "json"];
        let printed = self.compose(&args, Given::default()).await?;
        let containers = printed.lines().filter(|line| !line.trim().is_empty());
        let containers = containers.map(serde_json::from_str);
        containers.collect::<Result<_, _>>().map_err(|e| {
            Failure::new(format!(
                "nobody understands how Compose lists containers: {e}"
            ))
        })
    }

    pub(super) async fn snapshot(&self) -> Result<Snapshot, Failure> {
        let containers = self.containers().await?.into_iter();
        Ok(Snapshot(containers.map(|c| (c.id, c.state)).collect()))
    }

    /// Whether the engine has no container and no volume of the project.
    pub(super) async fn is_gone(&self, containers: &Snapshot) -> Result<bool, Failure> {
        Ok(containers.0.is_empty() && self.volumes().await?.is_empty())
    }

    /// Adds to the reason why the project does not start which services are to blame, and how
    /// to see their logs. The logs themselves can hold secrets.
    pub(super) async fn blame(&self, reason: Failure) -> Failure {
        let Ok(containers) = self.containers().await else {
            return reason;
        };
        let Some(worst) = containers.iter().filter_map(Container::trouble).max() else {
            return reason;
        };
        let services = containers.iter().filter(|c| c.trouble() == Some(worst));
        self.naming(&reason, services)
    }

    /// Fails when a service without a health check ends soon after it has started. Compose
    /// only waits until it runs, which it also does for a moment when it fails and is started
    /// again and again.
    pub(super) async fn require_lasting(&self) -> Result<(), Failure> {
        let mut containers = self.containers().await?;
        containers.retain(|c| {
            c.health == Health::NoCheck && matches!(c.state, State::Running | State::Restarting)
        });
        if containers.is_empty() {
            return Ok(());
        }
        let before = self.running_since(&containers).await?;
        sleep(LASTING).await;
        let after = self.running_since(&containers).await?;

        let runs = before.iter().zip(&after);
        let ended = containers.iter().zip(runs);
        let ended = ended.filter(|(_, (before, after))| after.is_none() || before != after);
        let mut ended = ended.map(|(container, _)| container).peekable();
        if ended.peek().is_none() {
            return Ok(());
        }
        let reason = Failure::new("a service ended soon after it had started");
        Err(self.naming(&reason, ended))
    }

    /// When each of the containers was started, in the same order, or nothing for one that does
    /// not run.
    async fn running_since(
        &self,
        containers: &[Container],
    ) -> Result<Vec<Option<String>>, Failure> {
        let format = r#"{{if eq .State.Status "running"}}{{.State.StartedAt}}{{end}}"#;
        let ids = containers.iter().map(|container| container.id.as_str());
        let args = ["container", "inspect", "--format", format];
        let args: Vec<_> = args.into_iter().chain(ids).collect();
        let printed = self.engine.docker(&args, Given::default()).await?;
        let since = printed.lines().map(str::to_owned);
        Ok(since
            .map(|time| Some(time).filter(|time| !time.is_empty()))
            .collect())
    }

    /// Adds to the reason which services it is about, and how to see their logs.
    fn naming<'c>(
        &self,
        reason: &Failure,
        services: impl Iterator<Item = &'c Container>,
    ) -> Failure {
        let mut services: Vec<_> = services.map(|c| c.service.as_str()).collect();
        services.sort_unstable();
        services.dedup();
        let named: Vec<_> = services.iter().map(|name| format!("`{name}`")).collect();
        let Self { engine, name } = self;
        Failure::new(format!(
            "{reason}; not running or not healthy: {}; for the logs, run `docker --host {engine} \
             compose -p {name} logs {}`",
            named.join(", "),
            services.join(" ")
        ))
    }

    /// Stops every container of the project. Compose finds them by their labels, and succeeds
    /// when there is none.
    pub(super) async fn stop(&self) -> Result<(), Failure> {
        self.compose(&["stop"], Given::default()).await.map(drop)
    }

    /// Removes whatever is there of the project, and returns what has to stay.
    pub(super) async fn remove(&self) -> Result<Vec<LeftBehind>, Failure> {
        // Compose goes by the labels when it gets a name and no file. With a file, it would
        // also delete a volume to which that file gives a name.
        let args = ["down", "--volumes", "--remove-orphans"];
        self.compose(&args, Given::default()).await?;

        let mut left = self.remove_images().await?;
        // Compose only mentions what it could not remove, and succeeds.
        for (what, names) in [
            ("volume", self.volumes().await?),
            ("network", self.networks().await?),
        ] {
            for name in names {
                left.push(LeftBehind {
                    part: format!("the {what} `{name}` on the engine at {}", self.engine),
                    because_of: self.users(what, &name).await?,
                });
            }
        }
        Ok(left)
    }

    /// Removes the images that were built for the project, also those that a later build has
    /// replaced, which have no name any more. An image that somebody built on top of one has
    /// the same label.
    async fn remove_images(&self) -> Result<Vec<LeftBehind>, Failure> {
        const NO_NAME: &str = "<none>";

        let format = "{{.Repository}} {{.Tag}} {{.ID}}";
        let images = self.labelled(&["image", "ls", "--all"], format).await?;
        let own = image_name(self.name, "");
        let mut left = Vec::new();
        for image in &images {
            let mut fields = image.split(' ');
            let (Some(name), Some(tag), Some(id)) = (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let image = if name.starts_with(&own) && tag != NO_NAME {
                format!("{name}:{tag}")
            } else if name == NO_NAME || name.starts_with(&own) {
                id.to_owned()
            } else {
                continue;
            };
            let args = ["image", "rm", &image];
            if let Err(reason) = self.engine.docker(&args, Given::default()).await {
                left.push(LeftBehind {
                    part: format!("the image `{image}` on the engine at {}", self.engine),
                    because_of: format!("what uses it: {reason}"),
                });
            }
        }
        Ok(left)
    }

    async fn volumes(&self) -> Result<Vec<String>, Failure> {
        self.labelled(&["volume", "ls"], "{{.Name}}").await
    }

    async fn networks(&self) -> Result<Vec<String>, Failure> {
        self.labelled(&["network", "ls"], "{{.Name}}").await
    }

    /// One line for each thing in a list of `docker` that belongs to the project.
    async fn labelled(&self, list: &[&str], format: &str) -> Result<Vec<String>, Failure> {
        let label = format!("label=com.docker.compose.project={}", self.name);
        let args = [list, &["--filter", &label, "--format", format]].concat();
        let printed = self.engine.docker(&args, Given::default()).await?;
        Ok(printed.lines().map(str::to_owned).collect())
    }

    /// The containers that use a volume or a network.
    async fn users(&self, what: &str, name: &str) -> Result<String, Failure> {
        let filter = format!("{what}={name}");
        let args = ["ps", "--all", "--filter", &filter, "--format", "{{.Names}}"];
        let printed = self.engine.docker(&args, Given::default()).await?;
        let users: Vec<_> = printed.lines().map(|user| format!("`{user}`")).collect();
        Ok(if users.is_empty() {
            "something that uses it".to_owned()
        } else {
            format!("the containers that use it: {}", users.join(", "))
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_container_that_failed_counts_more_than_one_that_waits_for_it() {
        for (state, health, exit_code, trouble) in [
            ("running", "", 0, None),
            ("running", "healthy", 0, None),
            ("running", "starting", 0, None),
            ("running", "unhealthy", 0, Some(Trouble::Failed)),
            ("restarting", "", 1, Some(Trouble::Failed)),
            ("exited", "", 3, Some(Trouble::Failed)),
            ("exited", "", 0, Some(Trouble::Ended)),
            ("created", "", 0, Some(Trouble::NotStarted)),
            ("removing", "", 0, Some(Trouble::NotStarted)),
        ] {
            let listed = json!({
                "ID": "a", "Service": "b", "State": state, "Health": health, "ExitCode": exit_code,
            });
            let container: Container = serde_json::from_value(listed).unwrap();
            assert_eq!(container.trouble(), trouble, "{state} {health}");
        }
        assert!(Trouble::Failed > Trouble::Ended && Trouble::Ended > Trouble::NotStarted);
    }
}
