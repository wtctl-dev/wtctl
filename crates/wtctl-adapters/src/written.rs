//! What the adapters share to read the settings that a config gives.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wtctl_model::{Setting, SettingContent, SettingPath, SettingProblem, SettingText};

use crate::{Failure, Values};

/// A text of the settings. A record can hold it, because it only names what is a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Written {
    Here(String),
    /// The values have it, once it is filled in.
    InValues(SettingPath),
}

impl Written {
    pub(crate) fn read(setting: &Setting, path: &SettingPath) -> Result<Self, SettingProblem> {
        match &setting.content {
            SettingContent::Text(SettingText::Plain(text)) => Ok(Self::Here(text.clone())),
            SettingContent::Text(SettingText::Named | SettingText::Open) => {
                Ok(Self::InValues(path.clone()))
            }
            SettingContent::List(_) | SettingContent::Map(_) => {
                Err(problem(path.clone(), setting, "it must be a text"))
            }
        }
    }

    /// What is known of the text without the values.
    pub(crate) fn here(&self) -> Option<&str> {
        match self {
            Self::Here(text) => Some(text),
            Self::InValues(_) => None,
        }
    }

    pub(crate) fn text<'a>(&'a self, values: &'a Values) -> Result<&'a str, Failure> {
        match self {
            Self::Here(text) => Ok(text),
            Self::InValues(path) => values.setting(path),
        }
    }
}

pub(crate) const NO_PORT: &str = "it must be a number from 1 to 65535";

pub(crate) fn port(text: &str) -> Option<u16> {
    // Rust would accept a plus sign too.
    let is_number = text.bytes().all(|b| b.is_ascii_digit());
    text.parse().ok().filter(|port| is_number && *port != 0)
}

/// The settings that are in `setting`. There are none when it is there without a value.
pub(crate) fn entries<'a>(
    setting: &'a Setting,
    path: &SettingPath,
    problems: &mut Vec<SettingProblem>,
) -> impl Iterator<Item = (&'a String, &'a Setting)> + use<'a> {
    let map: Option<&BTreeMap<_, _>> = match &setting.content {
        SettingContent::Map(settings) => Some(settings),
        SettingContent::Text(SettingText::Plain(text)) if text.is_empty() => None,
        SettingContent::Text(_) | SettingContent::List(_) => {
            problems.push(problem(
                path.clone(),
                setting,
                "it must hold settings by name",
            ));
            None
        }
    };
    map.into_iter().flatten()
}

pub(crate) fn problem(path: SettingPath, setting: &Setting, message: &str) -> SettingProblem {
    SettingProblem {
        path,
        line: setting.line,
        message: message.to_owned(),
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use serde_json::Value;

    use super::*;

    /// The settings as the config crate hands them over before anything is filled in.
    pub(crate) fn setting(written: &Value) -> Setting {
        let content = match written {
            Value::Object(map) => {
                let map = map.iter().filter(|(key, _)| *key != "kind");
                SettingContent::Map(map.map(|(k, v)| (k.clone(), setting(v))).collect())
            }
            Value::Array(items) => SettingContent::List(items.iter().map(setting).collect()),
            Value::String(text) if text.contains("${") => SettingContent::Text(SettingText::Open),
            Value::String(text) => SettingContent::Text(SettingText::Plain(text.clone())),
            Value::Null => SettingContent::Text(SettingText::Plain(String::new())),
            other => SettingContent::Text(SettingText::Plain(other.to_string())),
        };
        Setting { line: 1, content }
    }
}
