use std::collections::{BTreeMap, BTreeSet};

use wtctl_model::{ResourceText, SettingPath};

use crate::Failure;

/// The values that a record names. There is no text for one that cannot be decrypted.
#[derive(Debug, Default)]
pub struct Values {
    /// What the settings stand for that an adapter gets without their text.
    pub settings: BTreeMap<SettingPath, Option<ResourceText>>,
    /// The settings that stand for an output of another resource which is not there yet.
    /// Only a check gets any.
    pub later: BTreeSet<SettingPath>,
    /// What was made for the resource, by the names that the plan gave.
    pub made: BTreeMap<String, Option<ResourceText>>,
}

impl Values {
    pub fn setting(&self, path: &SettingPath) -> Result<&str, Failure> {
        if self.later.contains(path) {
            return Err(Failure::new(format!("its value `{path}` is not known yet")));
        }
        text(self.settings.get(path), path.as_str())
    }

    pub fn made(&self, name: &str) -> Result<&str, Failure> {
        text(self.made.get(name), name)
    }
}

fn text<'a>(value: Option<&'a Option<ResourceText>>, name: &str) -> Result<&'a str, Failure> {
    match value {
        Some(Some(text)) => Ok(text.as_str()),
        Some(None) => Err(Failure::new(format!(
            "its value `{name}` cannot be decrypted"
        ))),
        None => Err(Failure::new(format!("it has no value `{name}`"))),
    }
}
