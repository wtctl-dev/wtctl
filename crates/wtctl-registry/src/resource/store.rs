//! The tables of resources and of the secrets that commands supply for them. Nothing
//! else knows what they look like.

use std::collections::BTreeMap;

use rusqlite::types::Type;
use rusqlite::{Error, Row, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wtctl_model::{ListedResource, ResourceName, ResourceRecord, ResourceState, SettingsHash};

use crate::vault::{Place, Sealed};

/// The resources in the database, as one change sees them.
pub(super) struct Store<'a> {
    transaction: &'a Transaction<'a>,
}

/// Where a secret of a resource is kept.
pub(super) fn place(environment: &str, resource: &ResourceName, secret: &str) -> Place {
    let ResourceName { namespace, name } = resource;
    Place::new(&["resource_secret", environment, namespace, name, secret])
}

impl<'a> Store<'a> {
    pub(super) const fn new(transaction: &'a Transaction<'a>) -> Self {
        Self { transaction }
    }

    /// The resources of an environment, sorted by namespace and name.
    pub(super) fn read(&self, environment: &str) -> rusqlite::Result<Vec<ListedResource>> {
        self.transaction
            .prepare(
                "SELECT namespace, name, kind, record, uses, settings_form, settings_hash, state,
                        is_new
                 FROM resource WHERE environment = ?1 ORDER BY namespace, name",
            )?
            .query_map([environment], |row| {
                Ok(ListedResource {
                    record: ResourceRecord {
                        name: ResourceName {
                            namespace: row.get(0)?,
                            name: row.get(1)?,
                        },
                        kind: row.get(2)?,
                        details: from_json(row, 3)?,
                        uses: from_json(row, 4)?,
                        settings: SettingsHash {
                            form: row.get(5)?,
                            hash: row.get(6)?,
                        },
                    },
                    state: state(row, 7)?,
                    is_new: row.get(8)?,
                })
            })?
            .collect()
    }

    /// Takes the place of the resource with this name, and is new.
    pub(super) fn insert(
        &self,
        environment: &str,
        record: &ResourceRecord,
        state: ResourceState,
    ) -> rusqlite::Result<()> {
        // It is no `INSERT OR REPLACE`, which would delete the row that the values and
        // the secrets belong to.
        self.transaction.execute(
            "INSERT INTO resource (environment, namespace, name, kind, record, uses,
                                   settings_form, settings_hash, state, is_new)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, TRUE)
             ON CONFLICT DO UPDATE SET
                 kind = excluded.kind,
                 record = excluded.record,
                 uses = excluded.uses,
                 settings_form = excluded.settings_form,
                 settings_hash = excluded.settings_hash,
                 state = excluded.state,
                 is_new = excluded.is_new",
            params![
                environment,
                record.name.namespace,
                record.name.name,
                record.kind,
                to_json(&record.details)?,
                to_json(&record.uses)?,
                record.settings.form,
                record.settings.hash,
                text(state),
            ],
        )?;
        Ok(())
    }

    /// Returns whether there is such a resource.
    pub(super) fn set_state(
        &self,
        environment: &str,
        resource: &ResourceName,
        state: ResourceState,
    ) -> rusqlite::Result<bool> {
        let changed = self.transaction.execute(
            "UPDATE resource SET state = ?4
             WHERE environment = ?1 AND namespace = ?2 AND name = ?3",
            [
                environment,
                &resource.namespace,
                &resource.name,
                text(state),
            ],
        )?;
        Ok(changed > 0)
    }

    /// It does nothing when there is no such resource.
    pub(super) fn set_known(
        &self,
        environment: &str,
        resource: &ResourceName,
    ) -> rusqlite::Result<()> {
        self.transaction.execute(
            "UPDATE resource SET is_new = FALSE
             WHERE environment = ?1 AND namespace = ?2 AND name = ?3",
            [environment, &resource.namespace, &resource.name],
        )?;
        Ok(())
    }

    /// Returns whether there is such a resource.
    pub(super) fn set_settings(
        &self,
        environment: &str,
        resource: &ResourceName,
        settings: &SettingsHash,
    ) -> rusqlite::Result<bool> {
        let changed = self.transaction.execute(
            "UPDATE resource SET settings_form = ?4, settings_hash = ?5
             WHERE environment = ?1 AND namespace = ?2 AND name = ?3",
            params![
                environment,
                resource.namespace,
                resource.name,
                settings.form,
                settings.hash,
            ],
        )?;
        Ok(changed > 0)
    }

    pub(super) fn delete(
        &self,
        environment: &str,
        resource: &ResourceName,
    ) -> rusqlite::Result<()> {
        self.transaction.execute(
            "DELETE FROM resource WHERE environment = ?1 AND namespace = ?2 AND name = ?3",
            [environment, &resource.namespace, &resource.name],
        )?;
        Ok(())
    }

    /// The secrets of every resource of an environment, by the resource and then by
    /// their own name.
    pub(super) fn secrets(
        &self,
        environment: &str,
    ) -> rusqlite::Result<BTreeMap<(ResourceName, String), Sealed>> {
        self.transaction
            .prepare(
                "SELECT namespace, resource, name, sealed FROM resource_secret
                 WHERE environment = ?1",
            )?
            .query_map([environment], |row| {
                let resource = ResourceName {
                    namespace: row.get(0)?,
                    name: row.get(1)?,
                };
                Ok(((resource, row.get(2)?), Sealed::from_bytes(row.get(3)?)))
            })?
            .collect()
    }

    /// Takes the place of the secret with this name.
    pub(super) fn insert_secret(
        &self,
        environment: &str,
        resource: &ResourceName,
        name: &str,
        sealed: &Sealed,
    ) -> rusqlite::Result<()> {
        self.transaction.execute(
            "INSERT INTO resource_secret (environment, namespace, resource, name, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO UPDATE SET sealed = excluded.sealed",
            params![
                environment,
                resource.namespace,
                resource.name,
                name,
                sealed.as_bytes(),
            ],
        )?;
        Ok(())
    }

    /// Deletes every secret of the resource.
    pub(super) fn delete_secrets(
        &self,
        environment: &str,
        resource: &ResourceName,
    ) -> rusqlite::Result<()> {
        self.transaction.execute(
            "DELETE FROM resource_secret
             WHERE environment = ?1 AND namespace = ?2 AND resource = ?3",
            [environment, &resource.namespace, &resource.name],
        )?;
        Ok(())
    }
}

const READY: &str = "ready";
const CREATING: &str = "creating";
const RENEWING: &str = "renewing";

const fn text(state: ResourceState) -> &'static str {
    match state {
        ResourceState::Ready => READY,
        ResourceState::Creating => CREATING,
        ResourceState::Renewing => RENEWING,
    }
}

fn state(row: &Row<'_>, column: usize) -> rusqlite::Result<ResourceState> {
    match row.get_ref(column)?.as_str()? {
        READY => Ok(ResourceState::Ready),
        CREATING => Ok(ResourceState::Creating),
        RENEWING => Ok(ResourceState::Renewing),
        other => {
            let error = format!("there is no state {other:?} of a resource");
            Err(Error::FromSqlConversionFailure(
                column,
                Type::Text,
                error.into(),
            ))
        }
    }
}

fn from_json<T: DeserializeOwned>(row: &Row<'_>, column: usize) -> rusqlite::Result<T> {
    serde_json::from_str(row.get_ref(column)?.as_str()?)
        .map_err(|e| Error::FromSqlConversionFailure(column, Type::Text, e.into()))
}

fn to_json(value: &impl Serialize) -> rusqlite::Result<String> {
    serde_json::to_string(value).map_err(|e| Error::ToSqlConversionFailure(e.into()))
}
