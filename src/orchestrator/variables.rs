use std::collections::BTreeMap;

use wtctl_config::{Config, Namespace, Value};
use wtctl_model::{GeneratedValue, WantedValue};

/// The values that the server has to make, for every namespace.
pub(crate) fn wanted_values(config: &Config) -> Vec<WantedValue> {
    let mut wanted = Vec::new();
    for (namespace, content) in &config.namespaces {
        for (variable, value) in &content.variables {
            if let Value::Generated(generator) = value {
                wanted.push(WantedValue {
                    namespace: namespace.clone(),
                    variable: variable.clone(),
                    generator: *generator,
                });
            }
        }
    }
    wanted
}

/// The server has not made a value that the config asks for.
#[derive(Debug, thiserror::Error)]
#[error("it gave no value for {namespace}.{variable}")]
pub(crate) struct NoValue {
    namespace: String,
    variable: String,
}

/// What an app gets. `generated` can hold values of other namespaces too.
pub(crate) fn variables(
    name: &str,
    namespace: &Namespace,
    generated: &[GeneratedValue],
) -> Result<BTreeMap<String, String>, NoValue> {
    let made: BTreeMap<_, _> = generated
        .iter()
        .filter(|made| made.namespace == name)
        .map(|made| (&made.variable, &made.value))
        .collect();
    let variables = namespace.variables.iter().map(|(variable, value)| {
        let value = match value {
            Value::Text(text) => Some(text),
            Value::Generated(_) => made.get(variable).copied(),
        };
        let value = value.ok_or_else(|| NoValue {
            namespace: name.to_owned(),
            variable: variable.clone(),
        })?;
        Ok((variable.clone(), value.clone()))
    });
    variables.collect()
}
