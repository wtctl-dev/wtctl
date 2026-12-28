use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{Generator, Id, ValueOwner, VariableName};

/// What tells a resource from all others of an environment.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ResourceName {
    pub namespace: String,
    /// Its name in that namespace.
    pub name: String,
}

impl ResourceName {
    /// What the resource is called outside of wtctl, such as the name of a database. It
    /// has at most 48 characters. Postgres cuts a name at 63 bytes, and frameworks add to
    /// it.
    #[must_use]
    pub fn outside(&self, project: &Id, environment: &Id) -> String {
        /// What is left after both IDs, which have one length.
        const ROOM: usize = 24;
        /// Three bytes in hexadecimal.
        const HASH: usize = 6;

        // Hyphens stay as they are. Otherwise `a-b` with `c` and `a` with `b-c` would
        // have the same name.
        let own = format!("{}_{}", self.namespace, self.name);
        let own = if own.chars().count() <= ROOM {
            own
        } else {
            let start: String = own.chars().take(ROOM - 1 - HASH).collect();
            let [a, b, c, ..]: [u8; 32] = Sha256::digest(&own).into();
            format!("{start}_{a:02x}{b:02x}{c:02x}")
        };
        format!("wtctl_{project}_{environment}_{own}")
    }
}

impl fmt::Display for ResourceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.namespace, self.name)
    }
}

/// Whether a resource can have this name. It becomes part of the names of databases and
/// containers. Some of those ignore case, and Postgres cuts a name at 63 bytes.
#[must_use]
pub fn is_resource_name(name: &str) -> bool {
    name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// How far a resource has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    Ready,
    /// Somebody began to create it. Any part of it may be there.
    Creating,
    /// It is there with its data, and may not have the values that were made for it last.
    Renewing,
}

/// What a resource needs that is not its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uses {
    pub resources: Vec<ResourceName>,
    /// The variables whose generated values it uses.
    pub variables: Vec<VariableName>,
}

/// The resources that need a new value when those of these owners are replaced: each that
/// one belongs to, each that uses one, and each that uses such a resource, as far as the
/// links go.
#[must_use]
pub fn affected_by<'a>(
    replaced: &BTreeSet<ValueOwner>,
    records: &(impl Iterator<Item = &'a ResourceRecord> + Clone),
) -> BTreeSet<ResourceName> {
    let mut affected: BTreeSet<_> = replaced
        .iter()
        .filter_map(|owner| match owner {
            ValueOwner::Variable(_) => None,
            ValueOwner::Resource { resource, .. } => Some(resource.clone()),
        })
        .collect();
    let users = records.clone().filter(|record| {
        let mut variables = record.uses.variables.iter();
        variables.any(|name| replaced.contains(&ValueOwner::Variable(name.clone())))
    });
    affected.extend(users.map(|record| record.name.clone()));
    loop {
        let before = affected.len();
        for record in records.clone() {
            if record.uses.resources.iter().any(|r| affected.contains(r)) {
                affected.insert(record.name.clone());
            }
        }
        if affected.len() == before {
            return affected;
        }
    }
}

/// Tells whether the settings of a resource are still those that it was created with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsHash {
    /// The form of the text that was hashed. Hashes of two forms cannot be compared.
    pub form: u32,
    pub hash: String,
}

impl SettingsHash {
    /// Whether the settings are known to be others than the `earlier` ones. When the form
    /// is another one, nobody can tell, and nothing is rebuilt for that.
    #[must_use]
    pub fn is_change_from(&self, earlier: &Self) -> bool {
        self.form == earlier.form && self.hash != earlier.hash
    }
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
    /// It was created after the create hooks of its namespace last succeeded.
    pub is_new: bool,
}

/// A resource that an environment has, with everything that belongs to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredResource {
    pub record: ResourceRecord,
    pub state: ResourceState,
    /// It was created after the create hooks of its namespace last succeeded.
    pub is_new: bool,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_outside_of_wtctl_is_short_and_differs_from_any_other() {
        let [project, environment] = ["w8n3r6ty", "k7m2x9qd"].map(|id| Id::parse(id).unwrap());
        let outside = |namespace: &str, name: &str| {
            let resource = ResourceName {
                namespace: namespace.to_owned(),
                name: name.to_owned(),
            };
            resource.outside(&project, &environment)
        };
        let longest = "a".repeat(32);
        for (namespace, name, expected) in [
            ("api", "dev", "api_dev"),
            ("a-b", "c", "a-b_c"),
            ("a", "b-c", "a_b-c"),
            // Exactly 48 characters, and one more.
            ("storefront", "development-1", "storefront_development-1"),
            ("storefront", "development-10", "storefront_develo_6a212c"),
            ("storefront", "development-11", "storefront_develo_432a77"),
            (&longest, &longest, "aaaaaaaaaaaaaaaaa_9d2c78"),
        ] {
            let made = outside(namespace, name);
            assert_eq!(made, format!("wtctl_w8n3r6ty_k7m2x9qd_{expected}"));
            assert!(made.len() <= 48, "{made}");
        }
    }
}
