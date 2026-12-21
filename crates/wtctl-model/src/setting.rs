use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// What the config says of a resource, or a part of that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub line: u64,
    pub content: SettingContent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingContent {
    Text(SettingText),
    List(Vec<Setting>),
    Map(BTreeMap<String, Setting>),
}

/// How much of a text is known to whoever creates resources of a kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingText {
    /// All of it. It is no secret.
    Plain(String),
    /// It is a secret, or can change without the resource being another one. A record
    /// holds the path of the setting, and never the text.
    Named,
    /// It holds a reference that nobody has filled in. Nothing is created from it.
    Open,
}

/// Where a setting is in those of its resource, such as `server.password`. A dot in a key
/// is written as `\.`, so that no two settings have the same path.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SettingPath(String);

impl SettingPath {
    /// The setting `key` of the map that is here.
    #[must_use]
    pub fn key(&self, key: &str) -> Self {
        let key = key.replace('\\', r"\\").replace('.', r"\.");
        if self.0.is_empty() {
            Self(key)
        } else {
            Self(format!("{}.{key}", self.0))
        }
    }

    /// A part of the list that is here. The first is 0.
    #[must_use]
    pub fn item(&self, index: usize) -> Self {
        self.key(&index.to_string())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SettingPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Something in the settings of a resource that keeps it from being created.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{path}: {message}")]
pub struct SettingProblem {
    pub path: SettingPath,
    pub line: u64,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_with_dots_give_no_path_twice() {
        let path = |keys: &[&str]| {
            let start = SettingPath::default();
            keys.iter().fold(start, |path, key| path.key(key))
        };
        assert_eq!(path(&["server", "password"]).as_str(), "server.password");
        assert_ne!(path(&["a.b"]), path(&["a", "b"]));
        assert_ne!(path(&[r"a\.b"]), path(&[r"a\", "b"]));
        assert_ne!(path(&[r"a\.b"]), path(&["a.b"]));
    }
}
