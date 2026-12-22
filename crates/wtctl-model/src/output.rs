use std::collections::BTreeMap;

use crate::ResourceText;

/// The name of something that others can refer to in a resource, such as `URL`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutputName(String);

impl OutputName {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for OutputName {
    fn from(name: &str) -> Self {
        Self(name.to_owned())
    }
}

/// What a resource gives to whoever refers to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Plain(String),
    /// It holds a secret, such as an address with a password in it.
    Secret(ResourceText),
}

impl Output {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Plain(text) => text,
            Self::Secret(text) => text.as_str(),
        }
    }
}

pub type Outputs = BTreeMap<OutputName, Output>;
