//! The table of generated values. Nothing else knows what it looks like.

use std::collections::BTreeMap;

use rusqlite::types::Type;
use rusqlite::{Error, Transaction, params};
use serde_json::{Value, json};
use wtctl_model::{Generator, ResourceName, ValueOwner, VariableName};

use crate::vault::{Place, Sealed};

pub(super) struct Stored {
    /// What was asked for, and not what came of it: a port that is in the common
    /// range because its own was full still names its own.
    pub(super) generator: Generator,
    pub(super) value: Kept,
}

/// The form in which a value is in the database.
pub(super) enum Kept {
    Plain(String),
    Sealed(Sealed),
}

/// The generated values in the database, as one change sees them. What is read
/// stays true until the change ends.
pub(super) struct Store<'a> {
    /// It is private, so that a handler cannot pass over the methods.
    transaction: &'a Transaction<'a>,
}

/// The columns that tell whom a value belongs to.
struct Key<'a> {
    namespace: &'a str,
    resource: Option<&'a str>,
    name: &'a str,
}

impl<'a> From<&'a ValueOwner> for Key<'a> {
    fn from(owner: &'a ValueOwner) -> Self {
        match owner {
            ValueOwner::Variable(VariableName { namespace, name }) => Self {
                namespace,
                resource: None,
                name,
            },
            ValueOwner::Resource { resource, value } => Self {
                namespace: &resource.namespace,
                resource: Some(&resource.name),
                name: value,
            },
        }
    }
}

/// Where the value of an owner is kept.
pub(super) fn place(environment: &str, owner: &ValueOwner) -> Place {
    let Key {
        namespace,
        resource,
        name,
    } = owner.into();
    match resource {
        None => Place::new(&["generated_value", environment, namespace, name]),
        Some(resource) => Place::new(&["generated_value", environment, namespace, resource, name]),
    }
}

impl<'a> Store<'a> {
    pub(super) const fn new(transaction: &'a Transaction<'a>) -> Self {
        Self { transaction }
    }

    /// The values of an environment: first those of its variables, sorted by namespace
    /// and name, and then those of its resources.
    pub(super) fn read(&self, environment: &str) -> rusqlite::Result<BTreeMap<ValueOwner, Stored>> {
        self.transaction
            .prepare(
                "SELECT namespace, resource, name, kind, options, value, sealed
                 FROM generated_value WHERE environment = ?1",
            )?
            .query_map([environment], |row| {
                let namespace = row.get(0)?;
                let name = row.get(2)?;
                let owner = match row.get(1)? {
                    None => ValueOwner::Variable(VariableName { namespace, name }),
                    Some(resource) => ValueOwner::Resource {
                        resource: ResourceName {
                            namespace,
                            name: resource,
                        },
                        value: name,
                    },
                };
                let generator = generator(&row.get::<_, String>(3)?, &row.get::<_, String>(4)?)
                    .map_err(|e| Error::FromSqlConversionFailure(4, Type::Text, e.into()))?;
                let value = match row.get(6)? {
                    Some(sealed) => Kept::Sealed(Sealed::from_bytes(sealed)),
                    None => Kept::Plain(row.get(5)?),
                };
                Ok((owner, Stored { generator, value }))
            })?
            .collect()
    }

    /// The values of this kind that any environment has.
    pub(super) fn of_kind(&self, kind: &str) -> rusqlite::Result<Vec<String>> {
        self.transaction
            .prepare("SELECT value FROM generated_value WHERE kind = ?1")?
            .query_map([kind], |row| row.get(0))?
            .collect()
    }

    pub(super) fn insert(
        &self,
        environment: &str,
        owner: &ValueOwner,
        stored: &Stored,
    ) -> rusqlite::Result<()> {
        let key = Key::from(owner);
        let fields = serde_json::to_value(stored.generator)
            .map_err(|e| Error::ToSqlConversionFailure(e.into()))?;
        let (value, sealed) = match &stored.value {
            Kept::Plain(value) => (Some(value), None),
            Kept::Sealed(sealed) => (None, Some(sealed.as_bytes())),
        };
        self.transaction.execute(
            "INSERT INTO generated_value
                 (environment, namespace, resource, name, kind, options, value, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                environment,
                key.namespace,
                key.resource,
                key.name,
                stored.generator.kind(),
                fields["options"].to_string(),
                value,
                sealed,
            ],
        )?;
        Ok(())
    }

    pub(super) fn delete(&self, environment: &str, owner: &ValueOwner) -> rusqlite::Result<()> {
        let key = Key::from(owner);
        self.transaction.execute(
            "DELETE FROM generated_value
             WHERE environment = ?1 AND namespace = ?2 AND resource IS ?3 AND name = ?4",
            params![environment, key.namespace, key.resource, key.name],
        )?;
        Ok(())
    }
}

fn generator(kind: &str, options: &str) -> serde_json::Result<Generator> {
    let options: Value = serde_json::from_str(options)?;
    serde_json::from_value(json!({ "kind": kind, "options": options }))
}
