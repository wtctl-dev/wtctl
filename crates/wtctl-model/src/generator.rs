use serde::{Deserialize, Serialize};

/// What makes up the value of a variable for an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "options", rename_all = "snake_case")]
pub enum Generator {
    Port { range: PortRange },
}

impl Generator {
    /// The name of the kind that makes a port.
    pub const PORT: &str = "port";

    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Port { .. } => Self::PORT,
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

/// A value that the config asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantedValue {
    pub namespace: String,
    pub variable: String,
    pub generator: Generator,
}

/// A value that an environment has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedValue {
    pub namespace: String,
    pub variable: String,
    /// The one that made it.
    pub generator: Generator,
    pub value: String,
}
