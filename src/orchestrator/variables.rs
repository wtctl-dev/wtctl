use std::collections::BTreeMap;

use wtctl_config::{Config, Part, Reference, Template, Value};
use wtctl_model::{GeneratedValue, VariableName, WantedValue};

/// The most bytes that the name and the value of a variable with references can
/// have together. Linux accepts 128 KiB for one variable, with the `=` and the
/// byte at its end. Other systems have no such limit, but a config that works on
/// one system has to work on all.
const LONGEST_VARIABLE: usize = 128 * 1024 - 2;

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

/// What the app of a namespace gets in an environment. `generated` holds the
/// values that the server made there, for every namespace.
pub(crate) fn variables(
    config: &Config,
    namespace: &str,
    environment: &str,
    generated: Vec<GeneratedValue>,
) -> Result<BTreeMap<String, String>, VariablesError> {
    let generated = generated.into_iter();
    let mut made: BTreeMap<_, _> = generated.map(|made| (made.variable, made.value)).collect();
    let mut known = Known {
        environment,
        values: BTreeMap::new(),
    };
    for (name, value) in config.needed_by(namespace) {
        let value = match value {
            Value::Text(template) => known.fill(name, template)?,
            Value::Generated(_) => made
                .remove(name)
                .ok_or_else(|| VariablesError::NoValue(name.clone()))?,
        };
        known.values.insert(name, value);
    }
    let values = known.values.into_iter();
    Ok(values
        .filter(|(name, _)| name.namespace == namespace)
        .map(|(name, value)| (name.name.clone(), value))
        .collect())
}

/// What references can stand for.
struct Known<'a> {
    environment: &'a str,
    values: BTreeMap<&'a VariableName, String>,
}

impl Known<'_> {
    /// The value of the variable `name`, which holds `template`.
    fn fill(&self, name: &VariableName, template: &Template) -> Result<String, VariablesError> {
        // A text as it is written is as long as the config, and no longer.
        let longest = if template.has_references() {
            LONGEST_VARIABLE
        } else {
            usize::MAX
        };
        let mut value = String::new();
        for part in template.parts() {
            let text = match part {
                Part::Text(text) => text,
                Part::Reference(Reference::EnvironmentId) => self.environment,
                Part::Reference(Reference::Variable(other)) => {
                    let other = other.seen_from(&name.namespace);
                    let value = self.values.get(&other);
                    value.ok_or(VariablesError::NoValue(other))?
                }
            };
            // A short config can describe a value that no memory can hold.
            if name.name.len() + value.len() + text.len() > longest {
                return Err(VariablesError::TooLong(name.clone()));
            }
            value.push_str(text);
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use wtctl_config::{Parts, Source};
    use wtctl_model::{Generator, PortRange};

    use super::*;

    const ENVIRONMENT: &str = "k7m2x9qd";

    /// A config whose namespace `app` has the variables on these lines, and whose
    /// namespace `api` has a generated port.
    fn config(variables: &str) -> Config {
        let mut text = "project: w8n3r6ty\nnamespaces:\n  \
            api: {path: api, variables: {PORT: {generate: port}}}\n  \
            app:\n    path: .\n    variables:\n"
            .to_owned();
        for line in variables.lines() {
            writeln!(text, "      {line}").unwrap();
        }
        let file = "wtctl.yaml".to_owned();
        let found = Source {
            file,
            text: Ok(text),
        };
        Parts::new(vec![found]).unwrap().finish().unwrap()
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
            value: "21374".to_owned(),
        }
    }

    fn of_app(variables_of_app: &str) -> Result<BTreeMap<String, String>, VariablesError> {
        let config = config(variables_of_app);
        variables(&config, "app", ENVIRONMENT, vec![port()])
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
COPY: ${TEXT}",
        );
        let expected = [
            ("BASE_URL", "http://localhost:21374/"),
            ("HOST", "localhost:21374"),
            ("NAME", "shop-k7m2x9qd"),
            ("TEXT", "${NAME}"),
            ("COPY", "${NAME}"),
        ];
        let expected = expected.map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(found, Ok(BTreeMap::from(expected)));
    }

    #[test]
    fn a_value_that_the_server_did_not_make_is_an_error() {
        let config = config("URL: ${api.PORT}");
        let found = variables(&config, "app", ENVIRONMENT, Vec::new());
        assert_eq!(found, Err(VariablesError::NoValue(port().variable)));
    }

    #[test]
    fn references_can_be_of_any_depth() {
        let mut lines = "V10000: end\n".to_owned();
        for i in 0..10_000 {
            writeln!(lines, "V{i}: ${{V{}}}", i + 1).unwrap();
        }
        let found = of_app(&lines).unwrap();
        assert_eq!(found.len(), 10_001);
        assert!(found.values().all(|value| value == "end"));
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
    fn the_name_counts_towards_the_longest_variable() {
        let text = |length| "a".repeat(length);
        let value = LONGEST_VARIABLE - "NAME".len();
        let with = |length| of_app(&format!("A: {}\nNAME: ${{A}}", text(length)));
        assert_eq!(with(value).unwrap()["NAME"].len(), value);
        assert_eq!(
            with(value + 1),
            Err(VariablesError::TooLong(in_app("NAME")))
        );

        // Whether a text alone is too long is for the system to say.
        let alone = of_app(&format!("A: {}", text(LONGEST_VARIABLE)));
        assert_eq!(alone.unwrap()["A"].len(), LONGEST_VARIABLE);
    }
}
