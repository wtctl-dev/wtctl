use std::collections::BTreeSet;

use serde::Serialize;
use wtctl_config::{Config, Template, Value};
use wtctl_model::{ListedVaultValue, VaultName};

/// Why the vault gives no value for a reference.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NoVaultValue {
    #[error("the vault has no value {0}; store it with `wtctl vault set {0}`")]
    Missing(VaultName),
    #[error("the vault cannot decrypt its value {0}; store it again with `wtctl vault set {0}`")]
    Unreadable(VaultName),
}

impl NoVaultValue {
    pub(crate) const fn name(&self) -> &VaultName {
        match self {
            Self::Missing(name) | Self::Unreadable(name) => name,
        }
    }
}

/// How the config and the vault stand with a value.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Standing {
    pub(crate) name: VaultName,
    pub(crate) state: State,
    /// Whether the config refers to it.
    pub(crate) used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Stored,
    Missing,
    /// It is stored, but cannot be decrypted.
    Unreadable,
}

impl Standing {
    /// There is something when the config refers to the value and does not get it.
    pub(crate) fn gap(&self) -> Option<NoVaultValue> {
        match self.state {
            State::Missing if self.used => Some(NoVaultValue::Missing(self.name.clone())),
            State::Unreadable if self.used => Some(NoVaultValue::Unreadable(self.name.clone())),
            State::Stored | State::Missing | State::Unreadable => None,
        }
    }
}

/// The values of the vault that the app of a namespace needs, those of the variables
/// that it refers to included.
pub(crate) fn needed_from_vault(config: &Config, namespace: &str) -> Vec<VaultName> {
    let needed = config.needed_by(namespace).into_iter();
    let names: BTreeSet<_> = needed.flat_map(|(_, value)| names_in(value)).collect();
    names.into_iter().cloned().collect()
}

/// How it stands with every value that the vault has, and with those that any
/// namespace refers to, sorted by name. `listed` is what the vault has.
pub(crate) fn standings(config: &Config, listed: Vec<ListedVaultValue>) -> Vec<Standing> {
    let namespaces = config.namespaces.values();
    let mut used: BTreeSet<_> = namespaces
        .flat_map(|namespace| namespace.variables.values())
        .flat_map(names_in)
        .collect();
    let mut standings: Vec<_> = listed
        .into_iter()
        .map(|ListedVaultValue { name, is_readable }| Standing {
            state: if is_readable {
                State::Stored
            } else {
                State::Unreadable
            },
            used: used.remove(&name),
            name,
        })
        .collect();
    standings.extend(used.into_iter().map(|name| Standing {
        name: name.clone(),
        state: State::Missing,
        used: true,
    }));
    standings.sort_by(|a, b| a.name.cmp(&b.name));
    standings
}

fn names_in(value: &Value) -> impl Iterator<Item = &VaultName> {
    let template = match value {
        Value::Text(template) => Some(template),
        Value::Generated(_) => None,
    };
    template.into_iter().flat_map(Template::vault_names)
}
