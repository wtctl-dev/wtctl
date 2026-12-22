//! Fills in what the config says of resources.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;

use wtctl_adapters::{Adapters, Failure};
use wtctl_config::{Config, Node, Part, Reference, Resource, Template, Value};
use wtctl_model::{
    OutputName, ResourceName, SettingPath, SettingText, Uses, ValueOwner, VariableName, VaultName,
};

use super::resources::{Declared, Fragment, Named};
use super::variables::{LONGEST_VARIABLE, Missing, Sources, in_shell};
use super::vault::NoVaultValue;

/// The most bytes that a setting can have. No program can be given more in one argument.
pub(super) const LONGEST_SETTING: usize = LONGEST_VARIABLE;

/// Why the settings of the resources cannot be filled in.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum SettingsError {
    /// The server has not made a value that the config asks for.
    #[error("it gave no value for {0}")]
    NoValue(VariableName),
    #[error(transparent)]
    Missing(Missing),
    #[error(
        "the resource {resource} cannot be created: with the values of its references in place, \
         its setting `{setting}` is longer than {LONGEST_SETTING} bytes"
    )]
    TooLong {
        resource: ResourceName,
        setting: SettingPath,
    },
    #[error("the resource {resource} cannot be created: {reason}")]
    NoAdapter {
        resource: ResourceName,
        reason: Failure,
    },
}

/// The values that a resource needs and that nobody has given, whether its settings refer
/// to them or a variable does that they refer to. `gaps` are those that the vault does not
/// give.
pub(crate) fn missing_for_resources(
    config: &Config,
    gaps: &[NoVaultValue],
    shell: impl Fn(&str) -> Option<OsString>,
) -> Vec<Missing> {
    let needed = config.needed_by_resources();
    let templates: Vec<_> = needed.iter().flat_map(Node::templates).collect();
    let of_shell = templates.iter().flat_map(|text| text.shell_names());
    let of_shell: BTreeSet<_> = of_shell.collect();
    let of_vault = templates.iter().flat_map(|text| text.vault_names());
    let of_vault: BTreeSet<_> = of_vault.collect();

    let of_shell = of_shell.into_iter();
    let of_shell = of_shell.filter_map(|name| in_shell(name, &shell).err());
    let gaps = gaps.iter().filter(|gap| of_vault.contains(gap.name()));
    of_shell.chain(gaps.cloned().map(Missing::Vault)).collect()
}

/// Every resource of the config. Each reference is filled in, apart from outputs of
/// resources, which may not be there yet.
pub(crate) fn declared(
    config: &Config,
    adapters: &Adapters,
    sources: &Sources<'_, impl Fn(&str) -> Option<OsString>>,
) -> Result<Vec<Declared>, SettingsError> {
    let mut known = Known {
        sources,
        variables: BTreeMap::new(),
    };
    let mut declared = Vec::new();
    for node in config.needed_by_resources() {
        match node {
            Node::Variable(name, value) => {
                let expanded = match value {
                    Value::Text(template) => known.expand(&name.namespace, template),
                    Value::Generated(_) => known.generated(name),
                };
                known.variables.insert(name, expanded);
            }
            Node::Resource(name, resource) => {
                declared.push(known.fill(name, resource, adapters)?);
            }
        }
    }
    Ok(declared)
}

/// A part of a text in which every variable is replaced by what it stands for.
#[derive(Clone)]
enum Piece {
    /// It is in the config, or is the ID of the environment.
    Text(String),
    Shell {
        name: String,
        value: String,
    },
    Vault {
        name: VaultName,
        value: String,
    },
    Generated {
        variable: VariableName,
        value: String,
    },
    Output {
        resource: ResourceName,
        output: OutputName,
    },
}

impl Piece {
    /// The reference that stands for it, without a variable that only passes it on. There
    /// is none for a text.
    fn reference(&self) -> Option<String> {
        let inside = match self {
            Self::Text(_) => return None,
            Self::Shell { name, .. } => format!("shell.{name}"),
            Self::Vault { name, .. } => format!("vault.{name}"),
            Self::Generated { variable, .. } => variable.to_string(),
            Self::Output {
                resource: ResourceName { namespace, name },
                output,
            } => format!("{namespace}.resource.{name}.{}", output.as_str()),
        };
        Some(format!("${{{inside}}}"))
    }

    /// The text, unless it is a secret or can change while the resource stays the same.
    const fn plain(&self) -> Option<&String> {
        match self {
            Self::Text(text) | Self::Shell { value: text, .. } => Some(text),
            Self::Vault { .. } | Self::Generated { .. } | Self::Output { .. } => None,
        }
    }

    /// How many bytes it takes up at most, as a reference or as a value.
    fn size(&self) -> usize {
        let value = match self {
            Self::Text(text) => text,
            Self::Shell { value, .. }
            | Self::Vault { value, .. }
            | Self::Generated { value, .. } => value,
            Self::Output { .. } => "",
        };
        let reference = self.reference().unwrap_or_default();
        value.len().max(reference.len())
    }

    fn into_fragment(self) -> Fragment {
        match self {
            Self::Text(text) => Fragment::Text(text),
            Self::Shell { value, .. }
            | Self::Vault { value, .. }
            | Self::Generated { value, .. } => Fragment::Text(value),
            Self::Output { resource, output } => Fragment::Output { resource, output },
        }
    }
}

/// Why a text cannot be expanded. Whoever refers to it cannot be either.
#[derive(Clone)]
enum NotExpanded {
    NoValue(VariableName),
    Missing(Missing),
    TooLong,
}

type Expanded = Result<Vec<Piece>, NotExpanded>;

struct Known<'a, S> {
    sources: &'a Sources<'a, S>,
    variables: BTreeMap<&'a VariableName, Expanded>,
}

impl<S: Fn(&str) -> Option<OsString>> Known<'_, S> {
    fn generated(&self, variable: &VariableName) -> Expanded {
        let mut made = self.sources.generated.iter();
        let made = made.find(|made| made.variable == *variable);
        let made = made.ok_or_else(|| NotExpanded::NoValue(variable.clone()))?;
        let value = made.value.clone().ok_or_else(|| {
            let owner = ValueOwner::Variable(variable.clone());
            NotExpanded::Missing(Missing::Unreadable(owner))
        })?;
        Ok(vec![Piece::Generated {
            variable: variable.clone(),
            value,
        }])
    }

    /// The parts of a text that belongs to `namespace`.
    fn expand(&self, namespace: &str, template: &Template) -> Expanded {
        let mut pieces = Vec::new();
        let mut size = 0;
        for part in template.parts() {
            let added = match part {
                Part::Text(text) => vec![Piece::Text(text.clone())],
                Part::Reference(Reference::EnvironmentId) => {
                    vec![Piece::Text(self.sources.environment.to_owned())]
                }
                Part::Reference(Reference::Shell(name)) => {
                    let value = self.sources.in_shell(name).map_err(NotExpanded::Missing)?;
                    let name = name.clone();
                    vec![Piece::Shell { name, value }]
                }
                Part::Reference(Reference::Vault(name)) => {
                    let value = self.sources.in_vault(name);
                    let value = value.map_err(|gap| NotExpanded::Missing(gap.into()))?;
                    vec![Piece::Vault {
                        name: name.clone(),
                        value: value.to_owned(),
                    }]
                }
                Part::Reference(Reference::Output(output)) => vec![Piece::Output {
                    resource: output.seen_from(namespace),
                    output: output.output.clone(),
                }],
                Part::Reference(Reference::Variable(other)) => {
                    let other = other.seen_from(namespace);
                    match self.variables.get(&other) {
                        Some(expanded) => expanded.clone()?,
                        None => return Err(NotExpanded::NoValue(other)),
                    }
                }
            };
            // A short config can describe a text that no memory can hold.
            size += added.iter().map(Piece::size).sum::<usize>();
            if size > LONGEST_SETTING {
                return Err(NotExpanded::TooLong);
            }
            pieces.extend(added);
        }
        Ok(pieces)
    }

    fn fill(
        &self,
        name: &ResourceName,
        resource: &Resource,
        adapters: &Adapters,
    ) -> Result<Declared, SettingsError> {
        let mut named = BTreeMap::new();
        let mut used = Used::default();
        let mut errors = Vec::new();
        let settings = resource.settings.map(|path, template| {
            let filled = adapters
                .is_secret(&resource.kind, path)
                .map_err(|reason| SettingsError::NoAdapter {
                    resource: name.clone(),
                    reason,
                })
                .and_then(|is_secret| {
                    let pieces = self.expand(&name.namespace, template);
                    let pieces = pieces.map_err(|error| error.of(name, path))?;
                    used.add(&pieces);
                    Ok(filled(pieces, is_secret))
                });
            match filled {
                Ok(Filled::Plain(text)) => SettingText::Plain(text),
                Ok(Filled::Named(value)) => {
                    named.insert(path.clone(), value);
                    SettingText::Named
                }
                Err(error) => {
                    errors.push(error);
                    SettingText::Open
                }
            }
        });
        match errors.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(Declared {
                name: name.clone(),
                kind: resource.kind.clone(),
                settings,
                named,
                uses: used.into(),
            }),
        }
    }
}

impl NotExpanded {
    /// The same for a setting of a resource.
    fn of(self, resource: &ResourceName, setting: &SettingPath) -> SettingsError {
        match self {
            Self::NoValue(variable) => SettingsError::NoValue(variable),
            Self::Missing(missing) => SettingsError::Missing(missing),
            Self::TooLong => SettingsError::TooLong {
                resource: resource.clone(),
                setting: setting.clone(),
            },
        }
    }
}

enum Filled {
    Plain(String),
    Named(Named),
}

fn filled(pieces: Vec<Piece>, is_secret: bool) -> Filled {
    if !is_secret && let Some(text) = pieces.iter().map(Piece::plain).collect() {
        let text: Vec<&String> = text;
        return Filled::Plain(text.into_iter().map(String::as_str).collect());
    }
    let written = pieces.iter().filter_map(|piece| match piece.plain() {
        // With each `$` twice, no text looks like a reference.
        Some(text) if !is_secret => Some(text.replace('$', "$$")),
        // Of a secret, nothing but the reference may be told.
        Some(_) | None => piece.reference(),
    });
    Filled::Named(Named {
        written: written.collect(),
        secret: pieces.into_iter().map(Piece::into_fragment).collect(),
    })
}

#[derive(Default)]
struct Used {
    resources: BTreeSet<ResourceName>,
    variables: BTreeSet<VariableName>,
}

impl Used {
    fn add(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            match piece {
                Piece::Text(_) | Piece::Shell { .. } | Piece::Vault { .. } => {}
                Piece::Generated { variable, .. } => {
                    self.variables.insert(variable.clone());
                }
                Piece::Output { resource, .. } => {
                    self.resources.insert(resource.clone());
                }
            }
        }
    }
}

impl From<Used> for Uses {
    fn from(used: Used) -> Self {
        Self {
            resources: used.resources.into_iter().collect(),
            variables: used.variables.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use wtctl_model::{GeneratedValue, Generator, StoredVaultValue, TextLength, VaultSource};

    use super::super::resources::testing::{FakeStep, World, actions, adapters, name};
    use super::super::testing::read;
    use super::*;

    const ENVIRONMENT: &str = "k7m2x9qd";

    /// The namespace `app` has a variable for each kind of value, and these resources.
    fn config(resources: &str) -> Config {
        read(format!(
            "\
project: w8n3r6ty
namespaces:
  api:
    path: api
    variables:
      TOKEN: {{generate: text, secret: true}}
    resources:
      dev: {{kind: fake}}
  app:
    path: .
    variables:
      TEXT: a$b
      HOST: ${{shell.HOST}}
      ADMIN: ${{vault.ADMIN}}
      TOKEN: ${{api.TOKEN}}
      URL: ${{api.resource.dev.URL}}
    resources:
{resources}
"
        ))
    }

    fn shell(name: &str) -> Option<OsString> {
        (name == "HOST").then(|| "db$1".into())
    }

    fn sources() -> Sources<'static, fn(&str) -> Option<OsString>> {
        Sources {
            environment: ENVIRONMENT,
            generated: vec![GeneratedValue {
                variable: VariableName {
                    namespace: "api".to_owned(),
                    name: "TOKEN".to_owned(),
                },
                generator: Generator::Text {
                    length: TextLength::default(),
                    secret: true,
                },
                value: Some("t0ken".to_owned()),
            }],
            vault: vec![StoredVaultValue {
                name: "ADMIN".parse().unwrap(),
                source: VaultSource::Project,
                value: Some(b"s3cret".to_vec().try_into().unwrap()),
            }],
            outputs: BTreeMap::new(),
            shell,
        }
    }

    /// What `app.test` comes to when it is declared like this.
    fn test_resource(settings: &str) -> Result<Declared, SettingsError> {
        let config = config(&format!("      test: {{kind: fake, {settings}}}"));
        let declared = declared(&config, &adapters(), &sources())?;
        let mut declared = declared.into_iter();
        Ok(declared.find(|it| it.name == name("app.test")).unwrap())
    }

    /// A text shows as it is, and one that an adapter does not see as `written = secret`.
    fn shown(declared: &Declared) -> String {
        let mut texts = declared.settings.texts();
        assert_eq!(texts.len(), 1);
        let text = texts.remove(0);
        match text.text {
            SettingText::Plain(plain) => {
                assert!(declared.named.is_empty());
                plain.clone()
            }
            SettingText::Named => {
                let named = &declared.named[&text.path];
                let secret = named.secret.iter().map(|fragment| match fragment {
                    Fragment::Text(text) => text.clone(),
                    Fragment::Output { resource, output } => {
                        format!("<{resource} {}>", output.as_str())
                    }
                });
                format!("{} = {}", named.written, secret.collect::<String>())
            }
            SettingText::Open => panic!("nothing stays open"),
        }
    }

    #[test]
    fn an_adapter_sees_no_text_that_is_secret_or_can_change() {
        for (text, plain, secret) in [
            ("a$b", "a$b", " = a$b"),
            ("${TEXT}", "a$b", " = a$b"),
            ("${environment.id}", ENVIRONMENT, " = k7m2x9qd"),
            ("${shell.HOST}", "db$1", "${shell.HOST} = db$1"),
            ("${HOST}:1", "db$1:1", "${shell.HOST} = db$1:1"),
            (
                "${vault.ADMIN}",
                "${vault.ADMIN} = s3cret",
                "${vault.ADMIN} = s3cret",
            ),
            (
                "${ADMIN}",
                "${vault.ADMIN} = s3cret",
                "${vault.ADMIN} = s3cret",
            ),
            (
                "${api.TOKEN}",
                "${api.TOKEN} = t0ken",
                "${api.TOKEN} = t0ken",
            ),
            ("${TOKEN}", "${api.TOKEN} = t0ken", "${api.TOKEN} = t0ken"),
            (
                "${api.resource.dev.URL}",
                "${api.resource.dev.URL} = <api.dev URL>",
                "${api.resource.dev.URL} = <api.dev URL>",
            ),
            (
                "${URL}",
                "${api.resource.dev.URL} = <api.dev URL>",
                "${api.resource.dev.URL} = <api.dev URL>",
            ),
            (
                "${HOST}/${TEXT}/${ADMIN}",
                "db$$1/a$$b/${vault.ADMIN} = db$1/a$b/s3cret",
                "${shell.HOST}${vault.ADMIN} = db$1/a$b/s3cret",
            ),
        ] {
            let found = test_resource(&format!("size: '{text}'")).unwrap();
            assert_eq!(shown(&found), plain, "{text}");
            let found = test_resource(&format!("server: {{password: '{text}'}}")).unwrap();
            assert_eq!(shown(&found), secret, "{text}, as a password");
        }
    }

    #[test]
    fn what_a_resource_uses_is_found_through_variables() {
        let found = test_resource("tags: ['${URL}', '${api.resource.dev.SIZE}', '${TOKEN}']");
        let uses = found.unwrap().uses;
        assert_eq!(uses.resources, [name("api.dev")]);
        let variables: Vec<_> = uses.variables.iter().map(ToString::to_string).collect();
        assert_eq!(variables, ["api.TOKEN"]);
    }

    /// Each variable is twice as long as the one before.
    #[test]
    fn a_short_config_cannot_fill_the_memory() {
        let mut text = "project: w8n3r6ty\nnamespace: app\nvariables:\n  V0: aaaaaaaa\n".to_owned();
        for i in 1..60 {
            let last = i - 1;
            writeln!(text, "  V{i}: ${{V{last}}}${{V{last}}}").unwrap();
        }
        text.push_str("resources: {dev: {kind: fake, size: '${V59}'}}");
        let Err(error) = declared(&read(text), &adapters(), &sources()) else {
            panic!("no text is that long");
        };
        assert!(
            matches!(&error, SettingsError::TooLong { resource, setting }
                if *resource == name("app.dev") && setting.as_str() == "size"),
            "{error:?}"
        );
    }

    #[test]
    fn every_value_that_a_resource_lacks_is_listed() {
        let text = "\
project: w8n3r6ty
namespace: app
variables:
  ADMIN: ${vault.PG_ADMIN}
  STRIPE: ${vault.STRIPE}${shell.STRIPE}
resources:
  dev: {kind: fake, server: {password: '${ADMIN}'}}
  test: {kind: fake, tags: ['${shell.HOST}', '${shell.PORT}']}
";
        let gaps = ["PG_ADMIN", "STRIPE"];
        let gaps = gaps.map(|name| NoVaultValue::Missing(name.parse().unwrap()));
        let missing = missing_for_resources(&read(text.to_owned()), &gaps, shell);
        let missing: Vec<_> = missing.iter().map(ToString::to_string).collect();
        assert_eq!(
            missing,
            [
                "the shell has no variable PORT",
                "the vault has no value PG_ADMIN; store it with `wtctl vault set PG_ADMIN`",
            ]
        );
    }

    #[tokio::test]
    async fn an_output_gets_to_the_resource_that_uses_it() {
        let world = World::new().await;
        let config = |size: &str| {
            read(format!(
                "\
project: w8n3r6ty
namespace: app
resources:
  app: {{kind: fake, server: {{password: 'pw of ${{resource.dev.URL}}'}}}}
  dev: {{kind: fake, size: {size}}}
"
            ))
        };
        let with = |size| declared(&config(size), &adapters(), &sources()).unwrap();
        let url = async || {
            let outputs = world.resources.outputs().await.unwrap();
            let dev = outputs[&name("app.dev")].as_ref().unwrap();
            dev[&"URL".into()].as_str().to_owned()
        };

        // Nobody can tell the address before `dev` is recorded, and the check has to do
        // without.
        world.fail(FakeStep::Create, "app_app");
        assert!(world.set_up(with("1")).await.is_err());
        let report = world.set_up(with("1")).await.unwrap();
        assert_eq!(actions(&report), ["app.app finished", "app.dev kept"]);
        let first = url().await;
        let expected = format!("password pw of {first}");
        assert!(world.content("local/app_app").contains(&expected));

        // The new one has another address.
        let report = world.set_up(with("2")).await.unwrap();
        assert_eq!(actions(&report), ["app.app renewed", "app.dev rebuilt"]);
        let second = url().await;
        assert_ne!(first, second);
        let stored = world.stored().await;
        let secret = stored[0].secrets[0].text.as_ref().unwrap();
        assert_eq!(secret.as_str(), format!("pw of {second}"));
        let expected = format!("password pw of {second}");
        assert!(world.content("local/app_app").contains(&expected));
        assert!(!stored[0].record.details.to_string().contains("fake://"));
    }
}
