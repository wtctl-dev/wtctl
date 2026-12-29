//! The file that Compose reads after that of the project. It replaces what two copies of the
//! project would both want to have.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};

use super::settings::NamedPort;

/// What a Compose file has in which two copies can clash. Compose has filled it in.
#[derive(Debug, Deserialize)]
pub(super) struct ComposeFile {
    #[serde(default)]
    services: BTreeMap<String, Service>,
    #[serde(default)]
    networks: BTreeMap<String, Shared>,
    #[serde(default)]
    volumes: BTreeMap<String, Shared>,
}

#[derive(Debug, Deserialize)]
struct Service {
    container_name: Option<String>,
    image: Option<String>,
    build: Option<Build>,
    #[serde(default)]
    ports: Vec<IgnoredAny>,
    #[serde(default)]
    volumes: Vec<Mount>,
}

/// What a service sees at a path, such as a volume or a folder of this machine.
#[derive(Debug, Deserialize)]
struct Mount {
    r#type: String,
    /// A volume without one belongs to the container.
    source: Option<String>,
    target: String,
}

#[derive(Debug, Deserialize)]
struct Build {
    #[serde(default)]
    tags: Vec<IgnoredAny>,
}

/// A network or a volume.
#[derive(Debug, Deserialize)]
struct Shared {
    #[serde(default)]
    external: bool,
}

/// A named port, and the one of this machine that leads to it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Published<'a> {
    pub(super) inside: NamedPort<'a>,
    pub(super) outside: &'a str,
}

/// What the second file says of a part of the first.
#[derive(Debug, PartialEq, Eq)]
enum Change {
    /// The part goes, as if the first file did not have it.
    Reset,
    /// A text in place of the one that is there.
    Set(String),
    /// The value counts, and nothing of the first one.
    Override(Value),
    /// Only what is named here changes.
    Inside(BTreeMap<String, Self>),
}

impl fmt::Display for Change {
    /// JSON is YAML too, apart from the tags.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reset => f.write_str("!reset null"),
            Self::Set(text) => write!(f, "{}", Value::from(text.as_str())),
            Self::Override(value) => write!(f, "!override {value}"),
            Self::Inside(changes) => {
                f.write_str("{")?;
                for (index, (key, change)) in changes.iter().enumerate() {
                    let comma = if index == 0 { "" } else { ", " };
                    write!(f, "{comma}{}: {change}", Value::from(key.as_str()))?;
                }
                f.write_str("}")
            }
        }
    }
}

/// Changes nothing but these parts. One without a change is left out.
fn inside<K: Into<String>>(
    changes: impl IntoIterator<Item = (K, Option<Change>)>,
) -> Option<Change> {
    let changes = changes.into_iter();
    let changes = changes.filter_map(|(key, change)| Some((key.into(), change?)));
    let changes: BTreeMap<_, _> = changes.collect();
    (!changes.is_empty()).then_some(Change::Inside(changes))
}

fn write(services: Option<Change>, others: [(&str, Option<Change>); 2]) -> String {
    let all = inside([("services", services)].into_iter().chain(others));
    all.unwrap_or(Change::Inside(BTreeMap::new())).to_string()
}

/// With this second file, Compose can say what the first has although an `env_file` of these
/// services is missing. That of a service that is not started may be.
pub(super) fn without_env_files<'a>(services: impl Iterator<Item = &'a str>) -> String {
    let services = services.map(|name| (name, inside([("env_file", Some(Change::Reset))])));
    write(inside(services), [("networks", None), ("volumes", None)])
}

impl ComposeFile {
    pub(super) fn has(&self, service: &str) -> bool {
        self.services.contains_key(service)
    }

    /// Whether a service has a volume that goes with the project.
    pub(super) fn has_own_volumes(&self) -> bool {
        let is_external = |name: &String| self.volumes.get(name).is_some_and(|it| it.external);
        let mut mounts = self.services.values().flat_map(|service| &service.volumes);
        mounts.any(|mount| {
            mount.r#type == "volume" && !mount.source.as_ref().is_some_and(is_external)
        })
    }

    /// The image of each service, with the paths at which the service mounts something itself.
    pub(super) fn images(&self) -> impl Iterator<Item = (&str, BTreeSet<&String>)> {
        self.services.values().filter_map(|service| {
            let mounted = service.volumes.iter().map(|mount| &mount.target);
            Some((service.image.as_deref()?, mounted.collect()))
        })
    }

    /// The second file for the copy that is called `project`.
    pub(super) fn second(&self, project: &str, published: &[Published]) -> String {
        let services = self.services.iter().map(|(name, service)| {
            let ports = published.iter().filter(|port| port.inside.service == name);
            let ports: Vec<_> = ports.map(|port| port.to_json()).collect();
            let ports = if ports.is_empty() {
                (!service.ports.is_empty()).then_some(Change::Reset)
            } else {
                Some(Change::Override(ports.into()))
            };
            let builder = match (&service.build, &service.image) {
                (Some(_), _) => Some(name.as_str()),
                (None, Some(image)) => self.builder(image),
                (None, None) => None,
            };
            let image = builder.map(|builder| Change::Set(image_name(project, builder)));
            let has_tags = service.build.as_ref().is_some_and(|b| !b.tags.is_empty());
            let changes = inside([
                (
                    "build",
                    inside([("tags", has_tags.then_some(Change::Reset))]),
                ),
                (
                    "container_name",
                    service.container_name.as_ref().map(|_| Change::Reset),
                ),
                ("image", image),
                ("ports", ports),
            ]);
            (name, changes)
        });
        write(
            inside(services),
            [
                ("networks", without_names(&self.networks)),
                ("volumes", without_names(&self.volumes)),
            ],
        )
    }

    /// The service that builds the image. Another one that uses it has to get the new name
    /// too, because Compose would look for the old one in a registry.
    fn builder(&self, image: &str) -> Option<&str> {
        let tagged = |image: &str| match image.strip_suffix(":latest") {
            Some(name) => name.to_owned(),
            None => image.to_owned(),
        };
        let mut services = self.services.iter();
        let builder = services.find(|(_, service)| {
            let built = service.image.as_deref().filter(|_| service.build.is_some());
            built.is_some_and(|built| tagged(built) == tagged(image))
        });
        builder.map(|(name, _)| name.as_str())
    }
}

/// Without a name in the file, Compose names each after the project.
fn without_names(shared: &BTreeMap<String, Shared>) -> Option<Change> {
    let own = shared.iter().filter(|(_, shared)| !shared.external);
    inside(own.map(|(key, _)| (key, inside([("name", Some(Change::Reset))]))))
}

impl Published<'_> {
    fn to_json(self) -> Value {
        json!({
            "target": self.inside.port,
            "published": self.outside,
            "host_ip": "127.0.0.1",
            "protocol": "tcp",
        })
    }
}

/// The name for the image that is built for a service. It is the one that Compose would give
/// it, apart from what Docker does not allow: capitals, and different separators in a row.
pub(super) fn image_name(project: &str, service: &str) -> String {
    let is_separator = |c: char| matches!(c, '-' | '_' | '.');
    let mut name = String::new();
    for c in format!("{project}-{service}").to_lowercase().chars() {
        if is_separator(c) && name.ends_with(is_separator) {
            name.pop();
            name.push_str("--");
        } else {
            name.push(c);
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_file_replaces_what_can_clash() {
        let db = NamedPort {
            name: "db",
            service: "db",
            port: 5432,
        };
        let published = [Published {
            inside: db,
            outside: "20001",
        }];
        let port = r#"{"host_ip":"127.0.0.1","protocol":"tcp","published":"20001","target":5432}"#;
        let ports = format!(r#""ports": !override [{port}]"#);
        for (file, second) in [
            (json!({"services": {"a": {"image": "x"}}}), "{}".to_owned()),
            // The port is named, whether the file publishes it or not.
            (
                json!({"services": {"db": {"ports": [{"target": 1}, {"target": 5432}]}}}),
                format!(r#"{{"services": {{"db": {{{ports}}}}}}}"#),
            ),
            (
                json!({"services": {"db": {}}}),
                format!(r#"{{"services": {{"db": {{{ports}}}}}}}"#),
            ),
            // This one is not, and belongs to a profile.
            (
                json!({"services": {"a": {"ports": [{"target": 9229}], "profiles": ["x"]}}}),
                r#"{"services": {"a": {"ports": !reset null}}}"#.to_owned(),
            ),
            (
                json!({"services": {"a": {"container_name": "shop-db"}}}),
                r#"{"services": {"a": {"container_name": !reset null}}}"#.to_owned(),
            ),
            (
                json!({
                    "networks": {"default": {"name": "shop"}, "o": {"name": "o", "external": true}},
                    "volumes": {"data": {"name": "shop-data"}, "e": {"name": "e", "external": true}},
                }),
                r#"{"networks": {"default": {"name": !reset null}}, "volumes": {"data": {"name": !reset null}}}"#
                    .to_owned(),
            ),
            // Two services use the image that one of them builds.
            (
                json!({"services": {
                    "Web": {"build": {"context": ".", "tags": ["shop:dev"]}, "image": "shop"},
                    "other": {"image": "shops"},
                    "worker": {"image": "shop:latest"},
                }}),
                r#"{"services": {"Web": {"build": {"tags": !reset null}, "image": "p-web"}, "worker": {"image": "p-web"}}}"#
                    .to_owned(),
            ),
        ] {
            let read: ComposeFile = serde_json::from_value(file.clone()).unwrap();
            assert_eq!(read.second("p", &published), second, "{file}");
        }
    }

    #[test]
    fn docker_accepts_the_name_of_an_image() {
        for (project, service, name) in [
            ("wtctl_a_b_root_stack", "web", "wtctl_a_b_root_stack-web"),
            ("wtctl_a-_b", "Web_1", "wtctl_a--b-web_1"),
            ("a-", "b_.c", "a--b--c"),
        ] {
            assert_eq!(image_name(project, service), name);
        }
    }
}
