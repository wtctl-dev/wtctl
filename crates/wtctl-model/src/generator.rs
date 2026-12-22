use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{ResourceName, ValueOwner, VariableName};

/// What makes up the value of a variable for an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "options", rename_all = "snake_case")]
pub enum Generator {
    Port {
        range: PortRange,
    },
    /// Only a text can be secret. Every program can see which ports are in use.
    Text {
        length: TextLength,
        secret: bool,
    },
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

    /// Whether its values are for the vault.
    #[must_use]
    pub const fn is_secret(self) -> bool {
        match self {
            Self::Port { .. } => false,
            Self::Text { secret, .. } => secret,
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
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedValue {
    #[serde(flatten)]
    pub variable: VariableName,
    /// The one that made it.
    pub generator: Generator,
    /// There is none when it cannot be decrypted, and stays because a resource uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// So that no secret gets into a log by accident.
impl fmt::Debug for GeneratedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            variable,
            generator,
            value,
        } = self;
        let mut shown = f.debug_struct("GeneratedValue");
        shown
            .field("variable", variable)
            .field("generator", generator);
        if generator.is_secret() {
            shown.finish_non_exhaustive()
        } else {
            shown.field("value", value).finish()
        }
    }
}

/// A value that an environment has, for somebody who only looks at what there is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedValue {
    #[serde(flatten)]
    pub variable: VariableName,
    /// The one that made it.
    pub generator: Generator,
    /// There is none for a secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// What to do with a value that a resource uses, when its generator was changed or it
/// cannot be decrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InUse {
    /// It stays as it is, because nobody is there to give the resource a new one.
    Keep,
    /// The caller renews the resource afterwards.
    Replace,
}

/// Which values of an environment to replace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Environment,
    Namespace(String),
    /// The variable of this name in the namespace, with its value in every variant.
    Variable {
        namespace: String,
        name: String,
    },
}

impl Scope {
    #[must_use]
    pub fn holds(&self, owner: &ValueOwner) -> bool {
        match self {
            Self::Environment => true,
            Self::Namespace(namespace) => namespace == owner.namespace(),
            Self::Variable { namespace, name } => match owner {
                ValueOwner::Variable(variable) => {
                    variable.namespace == *namespace && variable.name == *name
                }
                ValueOwner::Resource { .. } => false,
            },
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
    /// The resources that need the new values. They count as unfinished until they have
    /// them.
    pub renewed: Vec<ResourceName>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SetName;

    #[test]
    fn only_a_secret_is_left_out_of_the_debug_form() {
        let shown = |secret| {
            let made = GeneratedValue {
                variable: SetName::default_of("app").variable("KEY"),
                generator: Generator::Text {
                    length: TextLength::default(),
                    secret,
                },
                value: Some("k7m2x9qd".to_owned()),
            };
            format!("{made:?}").contains("k7m2x9qd")
        };
        assert_eq!([shown(true), shown(false)], [false, true]);
    }
}
