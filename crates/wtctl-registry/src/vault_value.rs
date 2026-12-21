//! The values that a developer supplies for a project, and their table. Nothing
//! else knows what it looks like.

use std::sync::Arc;

use rusqlite::types::Type;
use rusqlite::{Error, OptionalExtension};
use wtctl_model::{ListedVaultValue, StoredVaultValue, VaultName, VaultValue};

use crate::vault::{Sealed, Vault};
use crate::{ChangeError, Registry};

impl Registry {
    /// Stores a value for `project`, in the place of the one that is there.
    pub async fn set_vault_value(
        &self,
        project: String,
        name: VaultName,
        value: VaultValue,
    ) -> Result<(), ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            let sealed = vault.seal(value.as_str())?;
            transaction.execute(
                "INSERT INTO vault_value (project, name, sealed) VALUES (?1, ?2, ?3)
                 ON CONFLICT DO UPDATE SET sealed = excluded.sealed",
                (project, name.as_str(), sealed.as_bytes()),
            )?;
            Ok::<_, ChangeError>(())
        })
        .await
    }

    /// Removes a value of `project`, and returns whether there was one.
    pub async fn remove_vault_value(
        &self,
        project: String,
        name: VaultName,
    ) -> Result<bool, ChangeError> {
        self.change(move |transaction| {
            let removed = transaction.execute(
                "DELETE FROM vault_value WHERE project = ?1 AND name = ?2",
                [&project, name.as_str()],
            )?;
            Ok::<_, Error>(removed > 0)
        })
        .await
    }

    /// Those of the values `names` that `project` has.
    pub async fn vault_values(
        &self,
        project: String,
        names: Vec<VaultName>,
    ) -> Result<Vec<StoredVaultValue>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            let mut select = transaction
                .prepare("SELECT sealed FROM vault_value WHERE project = ?1 AND name = ?2")?;
            let mut found = Vec::new();
            for name in names {
                let sealed = select.query_row([&project, name.as_str()], |row| row.get(0));
                if let Some(sealed) = sealed.optional()? {
                    let value = unseal(&vault, sealed);
                    found.push(StoredVaultValue { name, value });
                }
            }
            Ok::<_, Error>(found)
        })
        .await
    }

    /// Every value that `project` has, sorted by name, but only that it is there.
    pub async fn list_vault_values(
        &self,
        project: String,
    ) -> Result<Vec<ListedVaultValue>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            transaction
                .prepare("SELECT name, sealed FROM vault_value WHERE project = ?1 ORDER BY name")?
                .query_map([project], |row| {
                    let name: String = row.get(0)?;
                    let name = name
                        .parse()
                        .map_err(|e| Error::FromSqlConversionFailure(0, Type::Text, Box::new(e)))?;
                    Ok(ListedVaultValue {
                        name,
                        is_readable: unseal(&vault, row.get(1)?).is_some(),
                    })
                })?
                .collect()
        })
        .await
    }
}

/// There is nothing to return when the value cannot be decrypted.
fn unseal(vault: &Vault, sealed: Vec<u8>) -> Option<VaultValue> {
    let value = vault.unseal(&Sealed::from_bytes(sealed))?;
    value.into_bytes().try_into().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::open;

    fn name(name: &str) -> VaultName {
        name.parse().unwrap()
    }

    async fn set(registry: &Registry, project: &str, key: &str, value: &str) {
        let value = value.as_bytes().to_vec().try_into().unwrap();
        let set = registry.set_vault_value(project.to_owned(), name(key), value);
        set.await.unwrap();
    }

    /// The values `A` and `B` of a project, if it has them. One that cannot be
    /// decrypted is empty.
    async fn read(registry: &Registry, project: &str) -> [Option<String>; 2] {
        let names = ["A", "B"].map(name);
        let found = registry.vault_values(project.to_owned(), names.to_vec());
        let found = found.await.unwrap();
        names.map(|name| {
            let found = found.iter().find(|found| found.name == name)?;
            let value = found.value.as_ref().map(VaultValue::as_str);
            Some(value.unwrap_or_default().to_owned())
        })
    }

    #[tokio::test]
    async fn every_project_has_its_own_values() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let text = |text: &str| Some(text.to_owned());

        set(&registry, "app", "A", "one").await;
        set(&registry, "app", "B", "two").await;
        set(&registry, "zed", "A", "three").await;
        set(&registry, "app", "A", "four").await;
        assert_eq!(read(&registry, "app").await, [text("four"), text("two")]);
        assert_eq!(read(&registry, "zed").await, [text("three"), None]);

        for was_there in [true, false] {
            let removed = registry.remove_vault_value("app".to_owned(), name("A"));
            assert_eq!(removed.await.unwrap(), was_there);
        }
        assert_eq!(read(&registry, "app").await, [None, text("two")]);
        assert_eq!(read(&registry, "zed").await, [text("three"), None]);
    }

    #[tokio::test]
    async fn without_its_key_a_value_is_there_but_cannot_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        set(&registry, "app", "A", "one").await;
        set(&registry, "app", "B", "two").await;
        drop(registry);

        fs::remove_file(dir.path().join("vault.key")).unwrap();
        let registry = open(dir.path()).await;
        set(&registry, "app", "B", "three").await;
        let expected = [Some(String::new()), Some("three".to_owned())];
        assert_eq!(read(&registry, "app").await, expected);
        let listed = registry.list_vault_values("app".to_owned()).await.unwrap();
        let listed: Vec<_> = listed
            .iter()
            .map(|value| (value.name.as_str(), value.is_readable))
            .collect();
        assert_eq!(listed, [("A", false), ("B", true)]);
    }

    #[tokio::test]
    async fn nothing_of_a_value_is_left_when_it_is_overwritten_or_removed() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let sealed = async || {
            let read = registry.change(|transaction| {
                transaction.query_row("SELECT sealed FROM vault_value", [], |row| {
                    row.get::<_, Vec<u8>>(0)
                })
            });
            read.await.unwrap()
        };
        // Looks for the end, because the database cuts a long value into pieces.
        let is_in_database = |sealed: &[u8]| {
            let end = &sealed[sealed.len() - 40..];
            let content = fs::read(dir.path().join("wtctl.db")).unwrap();
            content.windows(end.len()).any(|found| found == end)
        };

        // The long one does not fit into one page of the database.
        for value in ["short".to_owned(), "long".repeat(5_000)] {
            set(&registry, "app", "A", &value).await;
            let first = sealed().await;
            assert!(is_in_database(&first));

            set(&registry, "app", "A", &value).await;
            let second = sealed().await;
            assert!(!is_in_database(&first) && is_in_database(&second));

            let removed = registry.remove_vault_value("app".to_owned(), name("A"));
            assert!(removed.await.unwrap());
            assert!(!is_in_database(&second));
        }
    }
}
