use serde::{Deserialize, Serialize};

use crate::VariableName;

/// What makes up the value of a variable for an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "options", rename_all = "snake_case")]
pub enum Generator {
    Port { range: PortRange },
    Text { length: TextLength },
}

impl Generator {
    /// The name of the kind that makes a port.
    pub const PORT: &str = "port";
    /// The name of the kind that makes a random text.
    pub const TEXT: &str = "text";

    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Port { .. } => Self::PORT,
            Self::Text { .. } => Self::TEXT,
        }
    }
}

/// Where the number of a port comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortRange {
    Web,
    Database,
    /// For every port that is in none of the others.
    Common,
}

impl PortRange {
    /// The ranges that a config can name.
    pub const NAMED: [(&str, Self); 2] = [("web", Self::Web), ("database", Self::Database)];
}

/// How many characters a random text has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextLength(u16);

impl TextLength {
    pub const LONGEST: Self = Self(1024);

    /// Returns nothing when `text` is not a whole number from 1 to the longest.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        // Rust would accept a plus sign too.
        let is_number = text.bytes().all(|b| b.is_ascii_digit());
        let length = text.parse().ok().filter(|_| is_number)?;
        (1..=Self::LONGEST.0)
            .contains(&length)
            .then_some(Self(length))
    }

    #[must_use]
    pub fn characters(self) -> usize {
        self.0.into()
    }
}

impl Default for TextLength {
    /// Enough for a key: each character is worth a little more than 5 bits.
    fn default() -> Self {
        Self(32)
    }
}

/// A value that the config asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantedValue {
    #[serde(flatten)]
    pub variable: VariableName,
    pub generator: Generator,
}

/// A value that an environment has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedValue {
    #[serde(flatten)]
    pub variable: VariableName,
    /// The one that made it.
    pub generator: Generator,
    pub value: String,
}

/// Which values of an environment to replace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Environment,
    Namespace(String),
    Variable(VariableName),
}

impl Scope {
    #[must_use]
    pub fn holds(&self, variable: &VariableName) -> bool {
        match self {
            Self::Environment => true,
            Self::Namespace(namespace) => *namespace == variable.namespace,
            Self::Variable(only) => only == variable,
        }
    }
}

/// What came of replacing the values of an environment.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rotation {
    /// The config asks for them, and they were made anew.
    pub rotated: Vec<VariableName>,
    /// The config no longer asks for them.
    pub removed: Vec<VariableName>,
}
