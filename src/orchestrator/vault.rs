use std::collections::BTreeSet;

use serde::{Serialize, Serializer};
use wtctl_config::{Config, Template};
use wtctl_model::{ListedVaultValue, SetName, VaultName, VaultSource};

/// Why the vault gives no value for a reference.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NoVaultValue {
    #[error("the vault has no value {0}; store it with `wtctl vault set {0}`")]
    Missing(VaultName),
    #[error("the vault cannot decrypt its value {0}; store it again with `wtctl vault set {0}`")]
    Unreadable(VaultName),
    /// That of the project does not take its place.
    #[error(
        "the vault cannot decrypt the value {0} of this environment; store it again with \
         `wtctl vault set {0} --environment`, or go back to that of the project with \
         `wtctl vault remove {0} --environment`"
    )]
    OwnUnreadable(VaultName),
}

impl NoVaultValue {
    /// Why nothing comes of a value that is stored but cannot be decrypted.
    pub(crate) const fn unreadable(name: VaultName, source: VaultSource) -> Self {
        match source {
            VaultSource::Project => Self::Unreadable(name),
            VaultSource::Environment => Self::OwnUnreadable(name),
        }
    }

    pub(crate) const fn name(&self) -> &VaultName {
        match self {
            Self::Missing(name) | Self::Unreadable(name) | Self::OwnUnreadable(name) => name,
        }
    }
}

/// How the config and the vault stand with a value.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    pub(crate) name: VaultName,
    pub(crate) state: State,
    /// Whether the config refers to it.
    pub(crate) used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Stored(VaultSource),
    Missing,
    /// It is stored, but cannot be decrypted.
    Unreadable(VaultSource),
}

impl Standing {
    /// There is something when the config refers to the value and does not get it.
    pub(crate) fn gap(&self) -> Option<NoVaultValue> {
        let name = || self.name.clone();
        let gap = match self.state {
            State::Stored(_) => None,
            State::Missing => Some(NoVaultValue::Missing(name())),
            State::Unreadable(source) => Some(NoVaultValue::unreadable(name(), source)),
        };
        gap.filter(|_| self.used)
    }
}

impl Serialize for Standing {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Fields<'a> {
            name: &'a VaultName,
            state: &'static str,
            source: Option<VaultSource>,
            used: bool,
        }

        let (state, source) = match self.state {
            State::Stored(source) => ("stored", Some(source)),
            State::Missing => ("missing", None),
            State::Unreadable(source) => ("unreadable", Some(source)),
        };
        let fields = Fields {
            name: &self.name,
            state,
            source,
            used: self.used,
        };
        fields.serialize(serializer)
    }
}

/// The values of the vault that a set of variables needs, those of the variables that it
/// refers to included.
pub(crate) fn needed_from_vault(config: &Config, set: SetName<'_>) -> Vec<VaultName> {
    let needed = config.needed_by(set).into_iter();
    names_in(needed.filter_map(|(_, value)| value.template()))
}

/// The values of the vault that the resources need, those of the variables that they
/// refer to included.
pub(crate) fn needed_from_vault_by_resources(config: &Config) -> Vec<VaultName> {
    let needed = config.needed_by_resources().into_iter();
    names_in(needed.flat_map(|node| node.templates()))
}

fn names_in<'a>(templates: impl Iterator<Item = &'a Template>) -> Vec<VaultName> {
    let names: BTreeSet<_> = templates.flat_map(Template::vault_names).collect();
    names.into_iter().cloned().collect()
}

/// How it stands with every value that the vault has, and with those that any
/// namespace refers to, sorted by name. `listed` is what the vault has.
pub(crate) fn standings(config: &Config, listed: Vec<ListedVaultValue>) -> Vec<Standing> {
    let mut used: BTreeSet<_> = config.templates().flat_map(Template::vault_names).collect();
    let mut standings: Vec<_> = listed
        .into_iter()
        .map(
            |ListedVaultValue {
                 name,
                 source,
                 is_readable,
             }| Standing {
                state: if is_readable {
                    State::Stored(source)
                } else {
                    State::Unreadable(source)
                },
                used: used.remove(&name),
                name,
            },
        )
        .collect();
    standings.extend(used.into_iter().map(|name| Standing {
        name: name.clone(),
        state: State::Missing,
        used: true,
    }));
    standings.sort_by(|a, b| a.name.cmp(&b.name));
    standings
}

#[cfg(test)]
mod tests {
    use super::super::testing::read;
    use super::*;

    #[test]
    fn a_value_that_only_a_resource_refers_to_is_used() {
        let text = "\
project: w8n3r6ty
namespace: app
variables: {ADMIN: '${vault.THROUGH}', KEY: '${vault.KEY}'}
resources:
  dev: {kind: fake, server: {password: '${vault.DIRECT}${ADMIN}'}}
";
        let config = read(text.to_owned());
        let standings = standings(&config, Vec::new());
        let used: Vec<_> = standings.iter().filter_map(Standing::gap).collect();
        let used: Vec<_> = used.iter().map(|gap| gap.name().to_string()).collect();
        assert_eq!(used, ["DIRECT", "KEY", "THROUGH"]);

        let needed = needed_from_vault_by_resources(&config).into_iter();
        let needed: Vec<_> = needed.map(|name| name.to_string()).collect();
        assert_eq!(needed, ["DIRECT", "THROUGH"]);
        assert_eq!(
            needed_from_vault(&config, SetName::default_of("app")).len(),
            2
        );
    }
}
