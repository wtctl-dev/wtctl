//! The tables of the values that a developer supplies: one for those of projects,
//! and one for those of environments. Nothing else knows what they look like.

use std::collections::BTreeMap;

use rusqlite::types::Type;
use rusqlite::{Error, Params, Row, Transaction};
use wtctl_model::{VaultName, VaultScope};

use crate::vault::{Place, Sealed};

/// The values in the database, as one change sees them.
pub(super) struct Store<'a> {
    transaction: &'a Transaction<'a>,
}

/// Where the value `name` of a scope is kept.
pub(super) fn place(scope: &VaultScope, name: &VaultName) -> Place {
    match scope {
        VaultScope::Project(project) => Place::new(&["vault_value", project, name.as_str()]),
        VaultScope::Environment { id, project } => {
            Place::new(&["vault_override", id, project, name.as_str()])
        }
    }
}

/// Reads the name of a value from the first column.
fn name(row: &Row<'_>) -> rusqlite::Result<VaultName> {
    let name: String = row.get(0)?;
    name.parse()
        .map_err(|e| Error::FromSqlConversionFailure(0, Type::Text, Box::new(e)))
}

impl<'a> Store<'a> {
    pub(super) const fn new(transaction: &'a Transaction<'a>) -> Self {
        Self { transaction }
    }

    pub(super) fn read(&self, scope: &VaultScope) -> rusqlite::Result<BTreeMap<VaultName, Sealed>> {
        match scope {
            VaultScope::Project(project) => self.select(
                "SELECT name, sealed FROM vault_value WHERE project = ?1",
                [project],
            ),
            VaultScope::Environment { id, project } => self.select(
                "SELECT name, sealed FROM vault_override WHERE environment = ?1 AND project = ?2",
                [id, project],
            ),
        }
    }

    fn select(
        &self,
        sql: &str,
        owner: impl Params,
    ) -> rusqlite::Result<BTreeMap<VaultName, Sealed>> {
        self.transaction
            .prepare(sql)?
            .query_map(owner, |row| {
                Ok((name(row)?, Sealed::from_bytes(row.get(1)?)))
            })?
            .collect()
    }

    /// Takes the place of the value that is there.
    pub(super) fn insert(
        &self,
        scope: &VaultScope,
        name: &VaultName,
        sealed: &Sealed,
    ) -> rusqlite::Result<()> {
        match scope {
            VaultScope::Project(project) => self.transaction.execute(
                "INSERT INTO vault_value (project, name, sealed) VALUES (?1, ?2, ?3)
                 ON CONFLICT DO UPDATE SET sealed = excluded.sealed",
                (project, name.as_str(), sealed.as_bytes()),
            ),
            VaultScope::Environment { id, project } => self.transaction.execute(
                "INSERT INTO vault_override (environment, project, name, sealed)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT DO UPDATE SET sealed = excluded.sealed",
                (id, project, name.as_str(), sealed.as_bytes()),
            ),
        }?;
        Ok(())
    }

    /// Returns whether there was one.
    pub(super) fn delete(&self, scope: &VaultScope, name: &VaultName) -> rusqlite::Result<bool> {
        let deleted = match scope {
            VaultScope::Project(project) => self.transaction.execute(
                "DELETE FROM vault_value WHERE project = ?1 AND name = ?2",
                [project, name.as_str()],
            ),
            VaultScope::Environment { id, project } => self.transaction.execute(
                "DELETE FROM vault_override
                 WHERE environment = ?1 AND project = ?2 AND name = ?3",
                [id, project, name.as_str()],
            ),
        }?;
        Ok(deleted > 0)
    }

    /// The names of what the environment has, for whichever project, sorted.
    pub(super) fn names_of(&self, environment: &str) -> rusqlite::Result<Vec<VaultName>> {
        self.transaction
            .prepare(
                "SELECT DISTINCT name FROM vault_override WHERE environment = ?1 ORDER BY name",
            )?
            .query_map([environment], name)?
            .collect()
    }

    /// Deletes what the environment has, for whichever project.
    pub(super) fn delete_all_of(&self, environment: &str) -> rusqlite::Result<()> {
        self.transaction.execute(
            "DELETE FROM vault_override WHERE environment = ?1",
            [environment],
        )?;
        Ok(())
    }
}
