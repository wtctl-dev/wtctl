use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::process::Output;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Failure;

/// The first version in which a second file can change a service that the first includes.
const OLDEST: Version = Version([2, 26, 0]);

/// The address of what containers run on, such as that of a socket. With it, a project is
/// found again from any other shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Engine(String);

/// What `docker` gets besides its arguments.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Given<'a> {
    pub(super) variables: &'a [(&'a str, &'a str)],
    /// What no message may repeat.
    pub(super) secrets: &'a [&'a str],
    pub(super) input: &'a str,
}

impl Engine {
    /// The one that `docker` uses in this shell.
    pub(super) async fn of_shell() -> Result<Self, Failure> {
        let format = "{{.Endpoints.docker.Host}}";
        let args = ["context", "inspect", "--format", format];
        let printed = run(&args, Given::default()).await?;
        Ok(Self(printed.trim().to_owned()))
    }

    /// Fails when nothing answers there.
    pub(super) async fn require(&self) -> Result<(), Failure> {
        let args = ["version", "--format", "{{.Server.Version}}"];
        let answer = self.docker(&args, Given::default()).await;
        answer.map(drop).map_err(|reason| {
            Failure::new(format!("the engine at {self} does not answer: {reason}"))
        })
    }

    /// The paths at which an image wants volumes, or nothing when the engine does not have it.
    pub(super) async fn volumes_of_image(&self, image: &str) -> Option<BTreeSet<String>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Config {
            volumes: Option<BTreeMap<String, Value>>,
        }

        let args = ["image", "inspect", "--format", "{{json .Config}}", image];
        let printed = self.docker(&args, Given::default()).await.ok()?;
        let config: Config = serde_json::from_str(&printed).ok()?;
        let volumes = config.volumes.unwrap_or_default();
        Some(volumes.into_keys().collect())
    }

    /// Runs `docker` with this engine, and returns what it printed.
    pub(super) async fn docker(&self, args: &[&str], given: Given<'_>) -> Result<String, Failure> {
        run(&[&["--host", &self.0], args].concat(), given).await
    }
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Fails when there is no Docker Compose that can do what is needed. It contacts no engine.
pub(super) async fn require_compose() -> Result<(), Failure> {
    let ran = output(&["compose", "version"], Given::default()).await?;
    if !ran.status.success() {
        let said = said(&ran, &[]);
        return Err(Failure::new(format!(
            "`docker` has no Docker Compose, which has to be installed: {said}"
        )));
    }
    let printed = String::from_utf8_lossy(&ran.stdout);
    let version = Version::of_compose(&printed)?;
    if version < OLDEST {
        return Err(Failure::new(format!(
            "Docker Compose has version {version}, and wtctl needs {OLDEST} or newer"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version([u32; 3]);

impl Version {
    /// Takes it from what `docker compose version` printed. `docker` can also be a script
    /// that calls `podman-compose`, which cannot remove a project without its file.
    fn of_compose(printed: &str) -> Result<Self, Failure> {
        let mut lines = printed.lines();
        let version = lines.find_map(|line| line.trim().strip_prefix("Docker Compose version "));
        let version = version.ok_or_else(|| {
            let printed = in_one_line(printed);
            Failure::new(format!(
                "`docker compose` is not Docker Compose, which has to be installed: it calls \
                 itself {printed:?}"
            ))
        })?;
        Self::parse(version).ok_or_else(|| {
            Failure::new(format!(
                "nobody can tell whether the version {version:?} of Docker Compose is {OLDEST} or \
                 newer"
            ))
        })
    }

    /// Parses a text such as `v2.27.0-desktop.2`.
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut parts = text.strip_prefix('v').unwrap_or(text).splitn(3, '.');
        let mut next = || {
            let part = parts.next()?;
            let end = part.find(|c: char| !c.is_ascii_digit());
            part[..end.unwrap_or(part.len())].parse().ok()
        };
        Some(Self([next()?, next()?, next()?]))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self([major, minor, patch]) = self;
        write!(f, "{major}.{minor}.{patch}")
    }
}

async fn run(args: &[&str], given: Given<'_>) -> Result<String, Failure> {
    let ran = output(args, given).await?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let said = said(&ran, given.secrets);
    Err(Failure::new(if said.is_empty() {
        format!("`docker` ended with {}", ran.status)
    } else {
        format!("`docker` failed: {said}")
    }))
}

async fn output(args: &[&str], given: Given<'_>) -> Result<Output, Failure> {
    let variables = given.variables.iter();
    let mut variables: Vec<_> = variables
        .map(|(name, value)| (*name, Some(*value)))
        .collect();
    // The first names files that nobody asked for. With the second, Compose refuses to
    // remove the services that are no longer in the file.
    variables.extend([
        ("COMPOSE_FILE", None),
        ("COMPOSE_IGNORE_ORPHANS", Some("false")),
    ]);
    let ran = wtctl_exec::run_with_input("docker", args, &variables, given.input).await;
    ran.map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            Failure::new("there is no `docker` on the `PATH`; install Docker with Docker Compose")
        } else {
            Failure::new(format!("`docker` cannot be run: {error}"))
        }
    })
}

/// What it said on standard error, in one line and without the secrets.
fn said(ran: &Output, secrets: &[&str]) -> String {
    let said = String::from_utf8_lossy(&ran.stderr);
    in_one_line(&without(&said, secrets))
}

/// Takes the secrets out, also where they are quoted.
fn without(text: &str, secrets: &[&str]) -> String {
    let quoted = secrets.iter().map(|secret| {
        let quoted = Value::from(*secret).to_string();
        quoted.trim_matches('"').to_owned()
    });
    let plain = secrets.iter().map(|secret| (*secret).to_owned());
    let mut hidden: Vec<_> = plain
        .chain(quoted)
        .filter(|text| !text.is_empty())
        .collect();
    // One can be a part of another.
    hidden.sort_by_key(|text| std::cmp::Reverse(text.len()));
    hidden.iter().fold(text.to_owned(), |text, secret| {
        text.replace(secret, "[secret]")
    })
}

fn in_one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_enough_docker_compose_is_accepted() {
        for (printed, is_enough) in [
            ("Docker Compose version v2.26.0\n", Some(true)),
            ("Docker Compose version v5.1.3", Some(true)),
            ("Docker Compose version 2.39.1", Some(true)),
            ("Docker Compose version v2.27.0-desktop.2", Some(true)),
            ("Docker Compose version v2.25.9", Some(false)),
            ("Docker Compose version v2.9.10", Some(false)),
            ("Docker Compose version dev", None),
            ("podman-compose version 2.30.0\npodman version 5.0.0", None),
            ("", None),
        ] {
            let version = Version::of_compose(printed).ok();
            assert_eq!(version.map(|v| v >= OLDEST), is_enough, "{printed}");
        }
    }

    #[test]
    fn no_secret_is_left_in_what_docker_said() {
        for (said, secrets, shown) in [
            ("a pw b pw", ["pw", ""], "a [secret] b [secret]"),
            // The shorter one would leave a part of the other.
            ("pw-long", ["pw", "pw-long"], "[secret]"),
            (r#"port "a\"b\nc""#, ["a\"b\nc", ""], r#"port "[secret]""#),
        ] {
            assert_eq!(without(said, &secrets), shown);
        }
    }
}
