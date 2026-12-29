use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wtctl_adapters::{Failure, Values};
use wtctl_model::{ResourceName, ResourceRecord, ResourceSecret, SettingPath, StoredResource};

use super::Declared;
use super::declared::FilledIn;

/// What the server keeps of a resource without understanding it.
#[derive(Serialize, Deserialize)]
pub(super) struct Details {
    /// That of the adapter.
    pub(super) record: Value,
    /// Where the value of each setting comes from that the record only names.
    stands_for: BTreeMap<SettingPath, Source>,
    /// The resources that say where this one is. A record of an earlier version has none.
    #[serde(default)]
    hosts: BTreeSet<ResourceName>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    /// The secret of the resource with this name.
    Secret(String),
}

impl Details {
    pub(super) fn new(record: Value, declared: &Declared, hosts: BTreeSet<ResourceName>) -> Self {
        let paths = declared.named.keys();
        Self {
            record,
            stands_for: paths
                .map(|path| (path.clone(), Source::Secret(secret_name(path))))
                .collect(),
            hosts,
        }
    }

    pub(super) fn read(record: &ResourceRecord) -> Result<Self, Failure> {
        Self::deserialize(&record.details)
            .map_err(|e| Failure::new(format!("its record cannot be read: {e}")))
    }

    pub(super) fn to_json(&self) -> Result<Value, Failure> {
        serde_json::to_value(self)
            .map_err(|e| Failure::new(format!("its record cannot be written: {e}")))
    }

    pub(super) const fn hosts(&self) -> &BTreeSet<ResourceName> {
        &self.hosts
    }

    /// The values that the record names.
    pub(super) fn values(&self, stored: &StoredResource) -> Values {
        let mut values = Values::default();
        for (path, source) in &self.stands_for {
            let found = match source {
                Source::Secret(name) => stored.secrets.iter().find(|secret| secret.name == *name),
            };
            if let Some(found) = found {
                values.settings.insert(path.clone(), found.text.clone());
            }
        }
        let made = stored.values.iter();
        values.made = made.map(|v| (v.name.clone(), v.text.clone())).collect();
        values
    }
}

/// How the server is to call the secret that a setting stands for.
fn secret_name(path: &SettingPath) -> String {
    path.to_string()
}

impl FilledIn {
    /// What an adapter can use before there is a record.
    pub(super) fn values(&self) -> Values {
        let mut values = Values::default();
        for (path, text) in &self.0 {
            if text.is_some() {
                values.settings.insert(path.clone(), text.clone());
            } else {
                values.later.insert(path.clone());
            }
        }
        values
    }

    /// What the server has to keep for `Details::values`.
    pub(super) fn secrets(&self) -> Vec<ResourceSecret> {
        let known = self.0.iter();
        let known = known.filter_map(|(path, text)| {
            Some(ResourceSecret {
                name: secret_name(path),
                text: text.clone()?,
            })
        });
        known.collect()
    }
}
