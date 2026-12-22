use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::OsString;

use wtctl_adapters::Failure;
use wtctl_config::{Config, Part, Reference, Template, Value};
use wtctl_model::{
    GeneratedValue, OutputName, Outputs, ResourceName, StoredVaultValue, ValueOwner, VariableName,
    VaultName, WantedValue,
};

use super::vault::NoVaultValue;

/// The most bytes that the name and the value of a variable with references can
/// have together. Linux accepts 128 KiB for one variable, with the `=` and the
/// byte at its end. Other systems have no such limit, but a config that works on
/// one system has to work on all.
pub(super) const LONGEST_VARIABLE: usize = 128 * 1024 - 2;

/// The values that the server has to make, for every namespace.
pub(crate) fn wanted_values(config: &Config) -> Vec<WantedValue> {
    let mut wanted = Vec::new();
    for (namespace, content) in &config.namespaces {
        for (name, value) in &content.variables {
            match value {
                Value::Text(_) => {}
                Value::Generated(generator) => wanted.push(WantedValue {
                    variable: VariableName {
                        namespace: namespace.clone(),
                        name: name.clone(),
                    },
                    generator: *generator,
                }),
            }
        }
    }
    wanted
}

/// Why an app cannot get its variables.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum VariablesError {
    /// The server has not made a value that the config asks for.
    #[error("it gave no value for {0}")]
    NoValue(VariableName),
    #[error(
        "the variable {0} is too long: with the values of its references in place, its name and \
         its value take up more than {LONGEST_VARIABLE} bytes, the most that a program can get"
    )]
    TooLong(VariableName),
}

/// What a variable of the config comes to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Resolved {
    Value(String),
    /// A program must not get a variable of this name, whoever has set it.
    Missing(Missing),
}

/// Why there is no value for a reference.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Missing {
    #[error("the shell has no variable {0}")]
    NotSet(String),
    #[error("the value of the variable {0} of the shell is not valid UTF-8")]
    NotUtf8(String),
    #[error(transparent)]
    Vault(#[from] NoVaultValue),
    #[error("the value {0} cannot be decrypted; run `wtctl attach` to replace it")]
    Unreadable(ValueOwner),
    #[error("the environment has no resource {0} yet; run `wtctl attach` to create it")]
    NoResource(ResourceName),
    #[error(
        "the resource {resource} cannot tell its {}: {reason}; run `wtctl attach` to bring it in \
         line with the config",
        output.as_str()
    )]
    NoOutput {
        resource: ResourceName,
        output: OutputName,
        reason: Failure,
    },
}

/// Where the values of an environment come from, apart from the config.
pub(crate) struct Sources<'a, S> {
    /// The ID of the environment.
    pub(crate) environment: &'a str,
    /// What the server made there, for every namespace.
    pub(crate) generated: Vec<GeneratedValue>,
    /// What the vault has of the values that the namespace needs.
    pub(crate) vault: Vec<StoredVaultValue>,
    /// What each resource gives that the environment has.
    pub(crate) outputs: BTreeMap<ResourceName, Result<Outputs, Failure>>,
    /// Looks up a variable of the caller's shell.
    pub(crate) shell: S,
}

impl<S: Fn(&str) -> Option<OsString>> Sources<'_, S> {
    pub(super) fn in_shell(&self, variable: &str) -> Result<String, Missing> {
        in_shell(variable, &self.shell)
    }

    pub(super) fn in_vault(&self, name: &VaultName) -> Result<&str, NoVaultValue> {
        let stored = self.vault.iter().find(|stored| stored.name == *name);
        let stored = stored.ok_or_else(|| NoVaultValue::Missing(name.clone()))?;
        match &stored.value {
            Some(value) => Ok(value.as_str()),
            None => Err(NoVaultValue::unreadable(name.clone(), stored.source)),
        }
    }

    fn output(&self, resource: &ResourceName, output: &OutputName) -> Result<&str, Missing> {
        let no_output = |reason| Missing::NoOutput {
            resource: resource.clone(),
            output: output.clone(),
            reason,
        };
        match self.outputs.get(resource) {
            None => Err(Missing::NoResource(resource.clone())),
            Some(Err(reason)) => Err(no_output(reason.clone())),
            Some(Ok(outputs)) => match outputs.get(output) {
                Some(value) => Ok(value.as_str()),
                // The config has given it another kind since.
                None => Err(no_output(Failure::new("it has none"))),
            },
        }
    }
}

pub(super) fn in_shell(
    variable: &str,
    shell: impl Fn(&str) -> Option<OsString>,
) -> Result<String, Missing> {
    let value = shell(variable).ok_or_else(|| Missing::NotSet(variable.to_owned()))?;
    value
        .into_string()
        .map_err(|_| Missing::NotUtf8(variable.to_owned()))
}

/// What the app of a namespace gets in an environment.
pub(crate) fn variables(
    config: &Config,
    namespace: &str,
    mut sources: Sources<'_, impl Fn(&str) -> Option<OsString>>,
) -> Result<BTreeMap<String, Resolved>, VariablesError> {
    let generated = std::mem::take(&mut sources.generated).into_iter();
    let mut made: BTreeMap<_, _> = generated.map(|made| (made.variable, made.value)).collect();
    let mut known = Known {
        sources,
        variables: BTreeMap::new(),
    };
    for (name, value) in config.needed_by(namespace) {
        let resolved = match value {
            Value::Text(template) => known.fill(name, template)?,
            Value::Generated(_) => made
                .remove(name)
                .ok_or_else(|| VariablesError::NoValue(name.clone()))?
                .map_or_else(
                    || Resolved::Missing(Missing::Unreadable(ValueOwner::Variable(name.clone()))),
                    Resolved::Value,
                ),
        };
        known.variables.insert(name, resolved);
    }
    let variables = known.variables.into_iter();
    Ok(variables
        .filter(|(name, _)| name.namespace == namespace)
        .map(|(name, resolved)| (name.name.clone(), resolved))
        .collect())
}

/// What references can stand for.
struct Known<'a, S> {
    sources: Sources<'a, S>,
    variables: BTreeMap<&'a VariableName, Resolved>,
}

impl<S: Fn(&str) -> Option<OsString>> Known<'_, S> {
    /// What the variable `name` comes to, which holds `template`.
    fn fill(&self, name: &VariableName, template: &Template) -> Result<Resolved, VariablesError> {
        // All of them come before the length is looked at, because a variable that
        // is not set cannot be too long.
        let mut texts: Vec<Cow<str>> = Vec::with_capacity(template.parts().len());
        for part in template.parts() {
            texts.push(match part {
                Part::Text(text) => text.into(),
                Part::Reference(Reference::EnvironmentId) => self.sources.environment.into(),
                Part::Reference(Reference::Shell(variable)) => {
                    match self.sources.in_shell(variable) {
                        Ok(value) => value.into(),
                        Err(missing) => return Ok(Resolved::Missing(missing)),
                    }
                }
                Part::Reference(Reference::Vault(name)) => match self.sources.in_vault(name) {
                    Ok(value) => value.into(),
                    Err(missing) => return Ok(Resolved::Missing(missing.into())),
                },
                Part::Reference(Reference::Output(output)) => {
                    let resource = output.seen_from(&name.namespace);
                    match self.sources.output(&resource, &output.output) {
                        Ok(value) => value.into(),
                        Err(missing) => return Ok(Resolved::Missing(missing)),
                    }
                }
                Part::Reference(Reference::Variable(other)) => {
                    let other = other.seen_from(&name.namespace);
                    match self.variables.get(&other) {
                        Some(Resolved::Value(value)) => value.into(),
                        // The reason is passed on, because that is what can be
                        // put right.
                        Some(Resolved::Missing(missing)) => {
                            return Ok(Resolved::Missing(missing.clone()));
                        }
                        None => return Err(VariablesError::NoValue(other)),
                    }
                }
            });
        }

        // A text as it is written is as long as the config, and no longer.
        let longest = if template.has_references() {
            LONGEST_VARIABLE
        } else {
            usize::MAX
        };
        let mut value = String::new();
        for text in texts {
            // A short config can describe a value that no memory can hold.
            if name.name.len() + value.len() + text.len() > longest {
                return Err(VariablesError::TooLong(name.clone()));
            }
            value.push_str(&text);
        }
        Ok(Resolved::Value(value))
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fmt::Write;
    use std::os::unix::ffi::OsStrExt;

    use wtctl_model::{Generator, Output, PortRange, VaultSource};

    use super::super::resources::testing::name as resource;
    use super::super::testing::read;
    use super::*;

    const ENVIRONMENT: &str = "k7m2x9qd";

    /// A config whose namespace `app` has the variables on these lines. Its
    /// namespace `api` has a generated port, and refers to the shell and the vault.
    fn config(variables: &str) -> Config {
        let mut text = "project: w8n3r6ty\nnamespaces:\n  \
            api: {path: api, variables: {PORT: {generate: port}, KEY: '${shell.API_KEY}', \
            MAIL_KEY: '${vault.MAIL}'}, resources: {ready: {kind: fake}, lost: {kind: fake}, \
            other: {kind: fake}, new: {kind: fake}}}\n  \
            app:\n    path: .\n    variables:\n"
            .to_owned();
        for line in variables.lines() {
            writeln!(text, "      {line}").unwrap();
        }
        read(text)
    }

    fn port() -> GeneratedValue {
        GeneratedValue {
            variable: VariableName {
                namespace: "api".to_owned(),
                name: "PORT".to_owned(),
            },
            generator: Generator::Port {
                range: PortRange::Common,
            },
            value: Some("21374".to_owned()),
        }
    }

    fn shell(name: &str) -> Option<OsString> {
        let value: &[u8] = match name {
            "HOME" => b"/home/ada",
            "EMPTY" => b"",
            "LATIN_1" => b"caf\xe9",
            _ => return None,
        };
        Some(OsStr::from_bytes(value).to_owned())
    }

    /// The vault has `TOKEN`, and cannot decrypt `LOST`.
    fn vault() -> Vec<StoredVaultValue> {
        let stored = |name: &str, value: Option<&str>| StoredVaultValue {
            name: name.parse().unwrap(),
            source: VaultSource::Project,
            value: value.map(|value| value.as_bytes().to_vec().try_into().unwrap()),
        };
        vec![stored("TOKEN", Some("a${PORT}")), stored("LOST", None)]
    }

    /// `ready` has all outputs, and nobody can tell those of `lost`.
    fn outputs() -> BTreeMap<ResourceName, Result<Outputs, Failure>> {
        let ready = Outputs::from([
            ("SIZE".into(), Output::Plain("7".to_owned())),
            (
                "URL".into(),
                Output::Secret("fake://a${PORT}".to_owned().into()),
            ),
        ]);
        let lost = Failure::new("its value `token` cannot be decrypted");
        BTreeMap::from([
            (resource("api.ready"), Ok(ready)),
            (resource("api.lost"), Err(lost)),
            (resource("api.other"), Ok(Outputs::new())),
        ])
    }

    fn of_app(variables_of_app: &str) -> Result<BTreeMap<String, Resolved>, VariablesError> {
        let sources = Sources {
            environment: ENVIRONMENT,
            generated: vec![port()],
            vault: vault(),
            outputs: outputs(),
            shell,
        };
        variables(&config(variables_of_app), "app", sources)
    }

    fn value(value: impl Into<String>) -> Resolved {
        Resolved::Value(value.into())
    }

    fn in_app(name: &str) -> VariableName {
        VariableName {
            namespace: "app".to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn a_reference_gives_the_value_it_refers_to() {
        let found = of_app(
            "BASE_URL: http://${HOST}/
HOST: localhost:${api.PORT}
NAME: shop-${environment.id}
TEXT: $${NAME}
COPY: ${TEXT}
DATA_DIR: ${shell.HOME}/${shell.EMPTY}data
LOGIN: user:${vault.TOKEN}",
        );
        let expected = [
            ("BASE_URL", "http://localhost:21374/"),
            ("HOST", "localhost:21374"),
            ("NAME", "shop-k7m2x9qd"),
            ("TEXT", "${NAME}"),
            ("COPY", "${NAME}"),
            ("DATA_DIR", "/home/ada/data"),
            // A value is not searched for references.
            ("LOGIN", "user:a${PORT}"),
        ];
        let expected = expected.map(|(name, text)| (name.to_owned(), value(text)));
        assert_eq!(found, Ok(BTreeMap::from(expected)));
    }

    #[test]
    fn what_depends_on_a_missing_variable_of_the_shell_is_missing_too() {
        let found = of_app(
            "DATA_DIR: ${shell.DATA_ROOT}/cache
LOG_DIR: ${DATA_DIR}/logs
TOKEN: key-${api.KEY}
PLACE: ${shell.LATIN_1}
PORT: ${api.PORT}",
        );
        let not_set = |name: &str| Resolved::Missing(Missing::NotSet(name.to_owned()));
        let expected = [
            ("DATA_DIR", not_set("DATA_ROOT")),
            ("LOG_DIR", not_set("DATA_ROOT")),
            ("TOKEN", not_set("API_KEY")),
            (
                "PLACE",
                Resolved::Missing(Missing::NotUtf8("LATIN_1".to_owned())),
            ),
            ("PORT", value("21374")),
        ];
        let expected = expected.map(|(name, resolved)| (name.to_owned(), resolved));
        assert_eq!(found, Ok(BTreeMap::from(expected)));
    }

    #[test]
    fn what_depends_on_a_missing_value_of_the_vault_is_missing_too() {
        let found = of_app(
            "MAIL_URL: smtp://${api.MAIL_KEY}@localhost
MAIL: ${MAIL_URL}
OLD: ${vault.LOST}",
        );
        let not_stored = NoVaultValue::Missing("MAIL".parse().unwrap());
        let lost = NoVaultValue::Unreadable("LOST".parse().unwrap());
        let expected = [
            ("MAIL_URL", not_stored.clone()),
            ("MAIL", not_stored),
            ("OLD", lost),
        ];
        let expected =
            expected.map(|(name, reason)| (name.to_owned(), Resolved::Missing(reason.into())));
        assert_eq!(found, Ok(BTreeMap::from(expected)));
    }

    #[test]
    fn an_output_is_that_of_the_resource_as_it_is() {
        let found = of_app(
            "SIZE: ${api.resource.ready.SIZE}
URL: ${api.resource.ready.URL}/db
NEW: ${api.resource.new.URL}
TOO: ${NEW}
LOST: ${api.resource.lost.URL}
OTHER: ${api.resource.other.URL}",
        );
        let not_there = Missing::NoResource(resource("api.new"));
        let no_output = |name: &str, reason: &str| Missing::NoOutput {
            resource: resource(name),
            output: "URL".into(),
            reason: Failure::new(reason),
        };
        let expected = [
            ("SIZE", value("7")),
            ("URL", value("fake://a${PORT}/db")),
            ("NEW", Resolved::Missing(not_there.clone())),
            ("TOO", Resolved::Missing(not_there)),
            (
                "LOST",
                Resolved::Missing(no_output(
                    "api.lost",
                    "its value `token` cannot be decrypted",
                )),
            ),
            // It was created with another kind than the config has by now.
            (
                "OTHER",
                Resolved::Missing(no_output("api.other", "it has none")),
            ),
        ];
        for (_, resolved) in &expected {
            if let Resolved::Missing(missing) = resolved {
                assert!(missing.to_string().contains("`wtctl attach`"), "{missing}");
            }
        }
        let expected = expected.map(|(name, resolved)| (name.to_owned(), resolved));
        assert_eq!(found, Ok(BTreeMap::from(expected)));
    }

    #[test]
    fn a_value_that_the_server_did_not_make_is_an_error() {
        let sources = Sources {
            environment: ENVIRONMENT,
            generated: Vec::new(),
            vault: Vec::new(),
            outputs: BTreeMap::new(),
            shell,
        };
        let found = variables(&config("URL: ${api.PORT}"), "app", sources);
        assert_eq!(found, Err(VariablesError::NoValue(port().variable)));
    }

    #[test]
    fn a_value_that_cannot_be_decrypted_is_missing_until_the_next_attach() {
        let sources = Sources {
            environment: ENVIRONMENT,
            generated: vec![GeneratedValue {
                value: None,
                ..port()
            }],
            vault: Vec::new(),
            outputs: BTreeMap::new(),
            shell,
        };
        let found = variables(&config("URL: ${api.PORT}"), "app", sources).unwrap();
        let missing = Missing::Unreadable(ValueOwner::Variable(port().variable));
        assert_eq!(
            missing.to_string(),
            "the value api.PORT cannot be decrypted; run `wtctl attach` to replace it"
        );
        assert_eq!(found["URL"], Resolved::Missing(missing));
    }

    #[test]
    fn references_can_be_of_any_depth() {
        let mut lines = "V10000: end\n".to_owned();
        for i in 0..10_000 {
            writeln!(lines, "V{i}: ${{V{}}}", i + 1).unwrap();
        }
        let found = of_app(&lines).unwrap();
        assert_eq!(found.len(), 10_001);
        assert!(found.values().all(|found| *found == value("end")));
    }

    #[test]
    fn a_value_that_grows_too_long_is_an_error() {
        let mut lines = "V40: a\n".to_owned();
        for i in 0..40 {
            writeln!(lines, "V{i}: ${{V{0}}}${{V{0}}}", i + 1).unwrap();
        }
        // `V23` has 2^17 bytes, which is one step too many.
        assert_eq!(of_app(&lines), Err(VariablesError::TooLong(in_app("V23"))));
    }

    #[test]
    fn a_variable_that_is_not_set_is_not_too_long() {
        let big = "a".repeat(LONGEST_VARIABLE);
        let found = of_app(&format!("A: {big}\nV: ${{A}}${{A}}${{shell.NOPE}}")).unwrap();
        let missing = Missing::NotSet("NOPE".to_owned());
        assert_eq!(found["V"], Resolved::Missing(missing));
    }

    #[test]
    fn the_name_counts_towards_the_longest_variable() {
        let text = |length| "a".repeat(length);
        let longest = LONGEST_VARIABLE - "NAME".len();
        let with = |length| of_app(&format!("A: {}\nNAME: ${{A}}", text(length)));
        assert_eq!(with(longest).unwrap()["NAME"], value(text(longest)));
        assert_eq!(
            with(longest + 1),
            Err(VariablesError::TooLong(in_app("NAME")))
        );

        // Whether a text alone is too long is for the system to say.
        let alone = of_app(&format!("A: {}", text(LONGEST_VARIABLE)));
        assert_eq!(alone.unwrap()["A"], value(text(LONGEST_VARIABLE)));
    }
}
