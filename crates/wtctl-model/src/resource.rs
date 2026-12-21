use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Generator, VariableName};

/// What tells a resource from all others of an environment.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ResourceName {
    pub namespace: String,
    /// Its name in that namespace.
    pub name: String,
}

impl fmt::Display for ResourceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.namespace, self.name)
    }
}

/// How far a resource has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    Ready,
    /// Somebody began to create it. Any part of it may be there.
    Creating,
}

/// What a resource needs that is not its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uses {
    pub resources: Vec<ResourceName>,
    /// The variables whose generated values it uses.
    pub variables: Vec<VariableName>,
}

/// Tells whether the settings of a resource are still those that it was created with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsHash {
    /// The form of the text that was hashed. Hashes of two forms cannot be compared.
    pub form: u32,
    pub hash: String,
}

/// What is known of a resource without its secrets. It is enough to find the resource
/// and remove it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceRecord {
    pub name: ResourceName,
    pub kind: String,
    /// Only whoever creates resources of this kind understands it. It names secrets,
    /// and never holds one.
    pub details: Value,
    pub uses: Uses,
    pub settings: SettingsHash,
}

/// A resource that an environment has, for somebody who only looks at what there is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedResource {
    pub record: ResourceRecord,
    pub state: ResourceState,
}

/// A resource that an environment has, with everything that belongs to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredResource {
    pub record: ResourceRecord,
    pub state: ResourceState,
    /// Those that were generated for it.
    pub values: Vec<StoredResourceValue>,
    /// Those that a command supplied.
    pub secrets: Vec<StoredResourceValue>,
}

/// A value that a resource needs to have generated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantedResourceValue {
    /// It is unique among those of the resource.
    pub name: String,
    pub generator: Generator,
}

/// A secret that a command supplies for a resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceSecret {
    /// It is unique among those of the resource.
    pub name: String,
    pub text: ResourceText,
}

/// What is stored of a value of a resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredResourceValue {
    pub name: String,
    /// There is none when it cannot be decrypted.
    pub text: Option<ResourceText>,
}

/// The text of a value of a resource. It can be a secret.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResourceText(String);

impl ResourceText {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ResourceText {
    fn from(text: String) -> Self {
        Self(text)
    }
}

/// So that no secret gets into a log by accident.
impl fmt::Debug for ResourceText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResourceText").finish_non_exhaustive()
    }
}
