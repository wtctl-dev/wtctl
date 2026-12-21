//! The table of generated values. Nothing else knows what it looks like.

use std::collections::BTreeMap;

use rusqlite::types::Type;
use rusqlite::{Error, Transaction, params};
use serde_json::{Value, json};
use wtctl_model::{Generator, VariableName};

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

/// Where the value of a variable is kept.
pub(super) fn place(environment: &str, name: &VariableName) -> Place {
    Place::new(&["generated_value", environment, &name.namespace, &name.name])
}

impl<'a> Store<'a> {
    pub(super) const fn new(transaction: &'a Transaction<'a>) -> Self {
        Self { transaction }
    }

    /// The values of an environment, sorted by namespace and variable.
    pub(super) fn read(
        &self,
        environment: &str,
    ) -> rusqlite::Result<BTreeMap<VariableName, Stored>> {
        self.transaction
            .prepare(
                "SELECT namespace, variable, kind, options, value, sealed
                 FROM generated_value WHERE environment = ?1",
            )?
            .query_map([environment], |row| {
                let name = VariableName {
                    namespace: row.get(0)?,
                    name: row.get(1)?,
                };
                let generator = generator(&row.get::<_, String>(2)?, &row.get::<_, String>(3)?)
                    .map_err(|e| Error::FromSqlConversionFailure(3, Type::Text, e.into()))?;
                let value = match row.get(5)? {
                    Some(sealed) => Kept::Sealed(Sealed::from_bytes(sealed)),
                    None => Kept::Plain(row.get(4)?),
                };
                Ok((name, Stored { generator, value }))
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
        name: &VariableName,
        stored: &Stored,
    ) -> rusqlite::Result<()> {
        let fields = serde_json::to_value(stored.generator)
            .map_err(|e| Error::ToSqlConversionFailure(e.into()))?;
        let (value, sealed) = match &stored.value {
            Kept::Plain(value) => (Some(value), None),
            Kept::Sealed(sealed) => (None, Some(sealed.as_bytes())),
        };
        self.transaction.execute(
            "INSERT INTO generated_value
                 (environment, namespace, variable, kind, options, value, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                environment,
                name.namespace,
                name.name,
                stored.generator.kind(),
                fields["options"].to_string(),
                value,
                sealed,
            ],
        )?;
        Ok(())
    }

    pub(super) fn delete(&self, environment: &str, name: &VariableName) -> rusqlite::Result<()> {
        self.transaction.execute(
            "DELETE FROM generated_value
             WHERE environment = ?1 AND namespace = ?2 AND variable = ?3",
            [environment, &name.namespace, &name.name],
        )?;
        Ok(())
    }
}

fn generator(kind: &str, options: &str) -> serde_json::Result<Generator> {
    let options: Value = serde_json::from_str(options)?;
    serde_json::from_value(json!({ "kind": kind, "options": options }))
}
