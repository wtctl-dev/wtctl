use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// What the config says of a resource, or a part of that. `T` is what is known of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting<T = SettingText> {
    pub line: u64,
    pub content: SettingContent<T>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingContent<T = SettingText> {
    Text(T),
    List(Vec<Setting<T>>),
    Map(BTreeMap<String, Setting<T>>),
}

impl<T> Setting<T> {
    /// The same setting with something else in the place of each text.
    #[must_use]
    pub fn map<U>(&self, mut replace: impl FnMut(&SettingPath, &T) -> U) -> Setting<U> {
        self.map_at(&SettingPath::default(), &mut replace)
    }

    fn map_at<U>(
        &self,
        path: &SettingPath,
        replace: &mut impl FnMut(&SettingPath, &T) -> U,
    ) -> Setting<U> {
        let content = match &self.content {
            SettingContent::Text(text) => SettingContent::Text(replace(path, text)),
            SettingContent::List(items) => {
                let items = items.iter().enumerate();
                let items = items.map(|(index, item)| item.map_at(&path.item(index), replace));
                SettingContent::List(items.collect())
            }
            SettingContent::Map(settings) => {
                let settings = settings.iter();
                let settings = settings.map(|(key, setting)| {
                    let setting = setting.map_at(&path.key(key), replace);
                    (key.clone(), setting)
                });
                SettingContent::Map(settings.collect())
            }
        };
        let line = self.line;
        Setting { line, content }
    }

    /// Every text in it, item by item and key by key.
    #[must_use]
    pub fn texts(&self) -> Vec<TextSetting<'_, T>> {
        let mut texts = Vec::new();
        self.add_texts(SettingPath::default(), &mut texts);
        texts
    }

    fn add_texts<'a>(&'a self, path: SettingPath, texts: &mut Vec<TextSetting<'a, T>>) {
        match &self.content {
            SettingContent::Text(text) => {
                let line = self.line;
                texts.push(TextSetting { path, line, text });
            }
            SettingContent::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    item.add_texts(path.item(index), texts);
                }
            }
            SettingContent::Map(settings) => {
                for (key, setting) in settings {
                    setting.add_texts(path.key(key), texts);
                }
            }
        }
    }
}

/// A text in the settings of a resource, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSetting<'a, T> {
    pub path: SettingPath,
    pub line: u64,
    pub text: &'a T,
}

impl<T: PartialEq> Setting<T> {
    /// Whether the two mean the same, on whichever lines they are.
    #[must_use]
    pub fn says_the_same(&self, other: &Self) -> bool {
        match (&self.content, &other.content) {
            (SettingContent::Text(one), SettingContent::Text(two)) => one == two,
            (SettingContent::List(one), SettingContent::List(two)) => {
                one.len() == two.len() && one.iter().zip(two).all(|(a, b)| a.says_the_same(b))
            }
            (SettingContent::Map(one), SettingContent::Map(two)) => {
                one.len() == two.len()
                    && one
                        .iter()
                        .zip(two)
                        .all(|((a, one), (b, two))| a == b && one.says_the_same(two))
            }
            (SettingContent::Text(_) | SettingContent::List(_) | SettingContent::Map(_), _) => {
                false
            }
        }
    }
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
