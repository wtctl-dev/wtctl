use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::is_variable_name;

/// The name of a value that a developer keeps in the vault.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VaultName(String);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "the name of a value holds only letters, digits and underscores, and does not start with a \
     digit"
)]
pub struct NotAVaultName;

impl VaultName {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for VaultName {
    type Err = NotAVaultName;

    fn from_str(text: &str) -> Result<Self, NotAVaultName> {
        if is_variable_name(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotAVaultName)
        }
    }
}

impl fmt::Display for VaultName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A value that a developer keeps in the vault. An environment variable can hold
/// it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VaultValue(String);

/// Why something cannot be a value of the vault. It does not hold the value.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotAVaultValue {
    #[error("it is empty")]
    Empty,
    #[error("it is not valid UTF-8")]
    NotUtf8,
    #[error("it holds a NUL character, which no environment variable can")]
    HoldsNul,
    #[error("it is longer than {} bytes", VaultValue::LONGEST)]
    TooLong,
}

impl VaultValue {
    /// The most bytes that it can have. A message between the CLI and the server has
    /// room for a dozen of that length.
    pub const LONGEST: usize = 65_536;

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<Vec<u8>> for VaultValue {
    type Error = NotAVaultValue;

    fn try_from(bytes: Vec<u8>) -> Result<Self, NotAVaultValue> {
        // The length comes first, because a value that is too long can have been
        // cut in the middle of a character.
        if bytes.len() > Self::LONGEST {
            return Err(NotAVaultValue::TooLong);
        }
        let text = String::from_utf8(bytes).map_err(|_| NotAVaultValue::NotUtf8)?;
        if text.is_empty() {
            Err(NotAVaultValue::Empty)
        } else if text.contains('\0') {
            Err(NotAVaultValue::HoldsNul)
        } else {
            Ok(Self(text))
        }
    }
}

/// So that no value gets into a log by accident.
impl fmt::Debug for VaultValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VaultValue").finish_non_exhaustive()
    }
}

/// What the vault has under a name that it was asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredVaultValue {
    pub name: VaultName,
    /// There is none when it cannot be decrypted.
    pub value: Option<VaultValue>,
}

/// A value of the vault, for somebody who only looks at what there is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedVaultValue {
    pub name: VaultName,
    /// Whether it can be decrypted.
    pub is_readable: bool,
}
