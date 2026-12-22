//! The values that a developer supplies, for a project or for one environment, and
//! which of the two applies.
//!
//! How they are kept is up to `store`. The vault encrypts them.

mod store;

use std::collections::BTreeMap;
use std::sync::Arc;

use rusqlite::Transaction;
use wtctl_model::{
    ListedVaultValue, StoredVaultValue, VaultName, VaultScope, VaultSource, VaultValue,
};

use crate::vault::Vault;
use crate::{ChangeError, Registry, environment};
use store::{Store, place};

/// Whatever names an environment counts as a use of it.
impl Registry {
    /// Stores a value in the place of the one that the scope has. It fails when the
    /// scope is an environment that is not there.
    pub async fn set_vault_value(
        &self,
        scope: VaultScope,
        name: VaultName,
        value: VaultValue,
    ) -> Result<(), ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            require(transaction, &scope)?;
            let sealed = vault.seal(value.as_str(), &place(&scope, &name))?;
            Store::new(transaction).insert(&scope, &name, &sealed)?;
            Ok::<_, ChangeError>(())
        })
        .await
    }

    /// Removes the value that the scope has, and returns whether there was one. It
    /// fails when the scope is an environment that is not there.
    pub async fn remove_vault_value(
        &self,
        scope: VaultScope,
        name: VaultName,
    ) -> Result<bool, ChangeError> {
        self.change(move |transaction| {
            require(transaction, &scope)?;
            Ok::<_, ChangeError>(Store::new(transaction).delete(&scope, &name)?)
        })
        .await
    }

    /// Those of the values `names` that apply in the scope. It fails when the scope is
    /// an environment that is not there: a program that was to get a value of its own
    /// must not get that of the project because the worktree was just detached.
    pub async fn vault_values(
        &self,
        scope: VaultScope,
        names: Vec<VaultName>,
    ) -> Result<Vec<StoredVaultValue>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            require(transaction, &scope)?;
            let mut applying = applying(transaction, &vault, &scope)?;
            let found = names.into_iter().filter_map(|name| {
                let (source, value) = applying.remove(&name)?;
                Some(StoredVaultValue {
                    name,
                    source,
                    value,
                })
            });
            Ok::<_, ChangeError>(found.collect())
        })
        .await
    }

    /// Every value that applies in the scope, sorted by name, but only that it is
    /// there. In an environment that is not there, those are the project's.
    pub async fn list_vault_values(
        &self,
        scope: VaultScope,
    ) -> Result<Vec<ListedVaultValue>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            record_use(transaction, &scope)?;
            let applying = applying(transaction, &vault, &scope)?.into_iter();
            let listed = applying.map(|(name, (source, value))| ListedVaultValue {
                name,
                source,
                is_readable: value.is_some(),
            });
            Ok::<_, ChangeError>(listed.collect())
        })
        .await
    }

    /// The names of the values that go with the environment when it is removed, sorted.
    /// They can be for several projects. It does not count as a use.
    pub async fn environment_vault_names(
        &self,
        environment: String,
    ) -> Result<Vec<VaultName>, ChangeError> {
        self.change(move |transaction| Store::new(transaction).names_of(&environment))
            .await
    }
}

/// Destroys the values of an environment that is about to be removed.
pub(crate) fn destroy_all_of(
    transaction: &Transaction<'_>,
    environment: &str,
) -> rusqlite::Result<()> {
    Store::new(transaction).delete_all_of(environment)
}

fn require(transaction: &Transaction<'_>, scope: &VaultScope) -> Result<(), ChangeError> {
    if record_use(transaction, scope)? {
        Ok(())
    } else {
        Err(ChangeError::NoEnvironment)
    }
}

/// Returns whether the scope is there, which a project always is.
fn record_use(transaction: &Transaction<'_>, scope: &VaultScope) -> rusqlite::Result<bool> {
    match scope {
        VaultScope::Project(_) => Ok(true),
        VaultScope::Environment { id, .. } => environment::record_use(transaction, id, None),
    }
}

/// The value that applies under each name. There is none when it cannot be decrypted.
/// That of the project does not take its place then: somebody wanted another one in
/// this environment, and a program must not get the shared one without a word.
fn applying(
    transaction: &Transaction<'_>,
    vault: &Vault,
    scope: &VaultScope,
) -> rusqlite::Result<BTreeMap<VaultName, (VaultSource, Option<VaultValue>)>> {
    let store = Store::new(transaction);
    // Those that come later take the place of those before.
    let scopes = match scope {
        VaultScope::Project(_) => vec![scope.clone()],
        VaultScope::Environment { project, .. } => {
            vec![VaultScope::Project(project.clone()), scope.clone()]
        }
    };
    let mut applying = BTreeMap::new();
    for scope in scopes {
        for (name, sealed) in store.read(&scope)? {
            let value = vault.unseal(&sealed, &place(&scope, &name));
            let value = value.and_then(|value| value.into_bytes().try_into().ok());
            applying.insert(name, (scope.source(), value));
        }
    }
    Ok(applying)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::testing::open;

    fn name(name: &str) -> VaultName {
        name.parse().unwrap()
    }

    fn project(id: &str) -> VaultScope {
        VaultScope::Project(id.to_owned())
    }

    /// An environment whose worktree uses a config of the project `app`.
    fn environment(id: &str) -> VaultScope {
        in_project(id, "app")
    }

    fn in_project(id: &str, project: &str) -> VaultScope {
        VaultScope::Environment {
            id: id.to_owned(),
            project: project.to_owned(),
        }
    }

    async fn set(registry: &Registry, scope: VaultScope, key: &str, value: &str) {
        let value = value.as_bytes().to_vec().try_into().unwrap();
        let set = registry.set_vault_value(scope, name(key), value);
        set.await.unwrap();
    }

    async fn remove(registry: &Registry, scope: VaultScope, key: &str) -> bool {
        let removed = registry.remove_vault_value(scope, name(key));
        removed.await.unwrap()
    }

    /// Whose the values `A` and `B` are that apply in a scope, and what they are.
    async fn read(registry: &Registry, scope: VaultScope) -> [String; 2] {
        let names = ["A", "B"].map(name);
        let found = registry.vault_values(scope, names.to_vec());
        let found = found.await.unwrap();
        names.map(|name| {
            let Some(found) = found.iter().find(|found| found.name == name) else {
                return "none".to_owned();
            };
            let whose = match found.source {
                VaultSource::Project => "shared",
                VaultSource::Environment => "own",
            };
            let value = found
                .value
                .as_ref()
                .map_or("unreadable", VaultValue::as_str);
            format!("{whose} {value}")
        })
    }

    /// Looks for the end, because the database cuts a long value into pieces.
    fn is_in_database(folder: &Path, sealed: &[u8]) -> bool {
        let end = &sealed[sealed.len() - 40..];
        let content = fs::read(folder.join("wtctl.db")).unwrap();
        content.windows(end.len()).any(|found| found == end)
    }

    #[tokio::test]
    async fn every_project_has_its_own_values() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;

        set(&registry, project("app"), "A", "one").await;
        set(&registry, project("app"), "B", "two").await;
        set(&registry, project("zed"), "A", "three").await;
        set(&registry, project("app"), "A", "four").await;
        let app = read(&registry, project("app")).await;
        assert_eq!(app, ["shared four", "shared two"]);
        let zed = read(&registry, project("zed")).await;
        assert_eq!(zed, ["shared three", "none"]);

        for was_there in [true, false] {
            assert_eq!(remove(&registry, project("app"), "A").await, was_there);
        }
        let app = read(&registry, project("app")).await;
        assert_eq!(app, ["none", "shared two"]);
        assert_eq!(read(&registry, project("zed")).await, zed);
    }

    #[tokio::test]
    async fn a_value_of_the_environment_comes_before_that_of_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let first = registry.create_environment("app", "1", "/a").await.unwrap();
        let second = registry.create_environment("app", "2", "/b").await.unwrap();

        set(&registry, environment(&first), "A", "one").await;
        assert_eq!(
            read(&registry, environment(&first)).await,
            ["own one", "none"]
        );
        assert_eq!(
            read(&registry, environment(&second)).await,
            ["none", "none"]
        );

        // Whatever happens to the value of the project, that of the environment stays.
        set(&registry, project("app"), "A", "two").await;
        set(&registry, project("app"), "B", "three").await;
        set(&registry, environment(&second), "B", "four").await;
        assert_eq!(
            read(&registry, environment(&first)).await,
            ["own one", "shared three"]
        );
        assert_eq!(
            read(&registry, environment(&second)).await,
            ["shared two", "own four"]
        );
        assert!(remove(&registry, project("app"), "B").await);
        assert_eq!(
            read(&registry, environment(&second)).await,
            ["shared two", "own four"]
        );

        for was_there in [true, false] {
            let removed = remove(&registry, environment(&first), "A").await;
            assert_eq!(removed, was_there);
            assert_eq!(
                read(&registry, environment(&first)).await,
                ["shared two", "none"]
            );
        }
    }

    #[tokio::test]
    async fn a_value_of_the_environment_is_for_one_project() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        set(&registry, in_project(&id, "app"), "A", "one").await;
        set(&registry, project("zed"), "A", "two").await;

        // Its worktree goes over to a config of another project, and back.
        let zed = read(&registry, in_project(&id, "zed")).await;
        assert_eq!(zed, ["shared two", "none"]);
        set(&registry, in_project(&id, "zed"), "B", "three").await;
        let zed = read(&registry, in_project(&id, "zed")).await;
        assert_eq!(zed, ["shared two", "own three"]);
        let app = read(&registry, in_project(&id, "app")).await;
        assert_eq!(app, ["own one", "none"]);

        // Both would go with the environment, and the value of the project would not.
        let names = registry.environment_vault_names(id.clone()).await;
        assert_eq!(names.unwrap(), ["A", "B"].map(name));

        // The database would not let it go with a value of either left.
        assert!(
            registry
                .remove_environment(id, Vec::new())
                .await
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn a_value_that_was_copied_to_another_row_cannot_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        set(&registry, project("app"), "A", "one").await;
        set(&registry, environment(&id), "A", "two").await;
        let copied = registry.change(|transaction| {
            transaction.execute(
                "UPDATE vault_override SET sealed = (SELECT sealed FROM vault_value)",
                [],
            )
        });
        assert_eq!(copied.await.unwrap(), 1);
        let own = read(&registry, environment(&id)).await;
        assert_eq!(own, ["own unreadable", "none"]);
    }

    #[tokio::test]
    async fn without_its_key_a_value_is_there_but_cannot_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        set(&registry, project("app"), "A", "one").await;
        set(&registry, environment(&id), "B", "two").await;
        drop(registry);

        fs::remove_file(dir.path().join("vault.key")).unwrap();
        let registry = open(dir.path()).await;
        // It does not take the place of the one that cannot be read.
        set(&registry, project("app"), "B", "three").await;
        assert_eq!(
            read(&registry, project("app")).await,
            ["shared unreadable", "shared three"]
        );
        assert_eq!(
            read(&registry, environment(&id)).await,
            ["shared unreadable", "own unreadable"]
        );
        for (scope, expected) in [
            (
                project("app"),
                [
                    ("A", VaultSource::Project, false),
                    ("B", VaultSource::Project, true),
                ],
            ),
            (
                environment(&id),
                [
                    ("A", VaultSource::Project, false),
                    ("B", VaultSource::Environment, false),
                ],
            ),
        ] {
            let listed = registry.list_vault_values(scope);
            let listed = listed.await.unwrap();
            let listed: Vec<_> = listed
                .iter()
                .map(|value| (value.name.as_str(), value.source, value.is_readable))
                .collect();
            assert_eq!(listed, expected);
        }
    }

    #[tokio::test]
    async fn an_environment_that_is_not_there_has_no_value_and_gets_none() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        set(&registry, project("app"), "A", "one").await;

        let value = b"two".to_vec().try_into().unwrap();
        let set = registry.set_vault_value(environment("k7m2x9qd"), name("A"), value);
        assert!(matches!(set.await, Err(ChangeError::NoEnvironment)));
        let removed = registry.remove_vault_value(environment("k7m2x9qd"), name("A"));
        assert!(matches!(removed.await, Err(ChangeError::NoEnvironment)));
        let read = registry.vault_values(environment("k7m2x9qd"), vec![name("A")]);
        assert!(matches!(read.await, Err(ChangeError::NoEnvironment)));
        // Whoever only looks sees what a worktree that is not attached would get.
        let listed = registry.list_vault_values(environment("k7m2x9qd"));
        assert_eq!(listed.await.unwrap()[0].source, VaultSource::Project);
    }

    #[tokio::test]
    async fn the_values_of_an_environment_go_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let gone = registry.create_environment("app", "1", "/a").await.unwrap();
        let kept = registry.create_environment("app", "2", "/b").await.unwrap();
        set(&registry, project("app"), "A", "one").await;
        set(&registry, environment(&gone), "A", "two").await;
        set(&registry, environment(&kept), "A", "three").await;
        let sealed = async |scope: VaultScope| {
            let read = registry.change(move |transaction| Store::new(transaction).read(&scope));
            read.await.unwrap()[&name("A")].as_bytes().to_owned()
        };
        let [of_gone, of_kept] = [
            sealed(environment(&gone)).await,
            sealed(environment(&kept)).await,
        ];
        assert!(is_in_database(dir.path(), &of_gone));

        let removed = registry.remove_environment(gone, Vec::new()).await.unwrap();
        assert!(removed.is_some());
        assert!(!is_in_database(dir.path(), &of_gone));
        assert!(is_in_database(dir.path(), &of_kept));
        assert_eq!(
            read(&registry, environment(&kept)).await,
            ["own three", "none"]
        );
        assert_eq!(
            read(&registry, project("app")).await,
            ["shared one", "none"]
        );
    }

    #[tokio::test]
    async fn nothing_of_a_value_is_left_when_it_is_overwritten_or_removed() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let sealed = async || {
            let read = registry.change(|transaction| Store::new(transaction).read(&project("app")));
            read.await.unwrap()[&name("A")].as_bytes().to_owned()
        };
        let is_in_database = |sealed: &[u8]| is_in_database(dir.path(), sealed);

        // The long one does not fit into one page of the database.
        for value in ["short".to_owned(), "long".repeat(5_000)] {
            set(&registry, project("app"), "A", &value).await;
            let first = sealed().await;
            assert!(is_in_database(&first));

            set(&registry, project("app"), "A", &value).await;
            let second = sealed().await;
            assert!(!is_in_database(&first) && is_in_database(&second));

            assert!(remove(&registry, project("app"), "A").await);
            assert!(!is_in_database(&second));
        }
    }
}
