//! Which create hooks have succeeded in which environment. Nothing else knows what their table
//! looks like.
//!
//! Whether a namespace has any hooks, only the caller knows.

use std::sync::Arc;

use rusqlite::Transaction;
use wtctl_model::ResourceName;

use crate::resource::Resources;
use crate::{ChangeError, Registry, environment};

impl Registry {
    /// The namespaces whose create hooks have succeeded in the environment, sorted. It fails
    /// when there is no such environment, and does not count as a use of it.
    pub async fn finished_hooks(&self, environment: String) -> Result<Vec<String>, ChangeError> {
        self.change(move |transaction| {
            require(transaction, &environment)?;
            let namespaces = transaction
                .prepare(
                    "SELECT namespace FROM finished_hooks WHERE environment = ?1
                     ORDER BY namespace",
                )?
                .query_map([environment], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok::<_, ChangeError>(namespaces)
        })
        .await
    }

    /// Records that the create hooks of the namespace are about to run. They are due from then
    /// on, until they have finished. It fails when there is no such environment.
    pub async fn begin_hooks(
        &self,
        environment: String,
        namespace: String,
    ) -> Result<(), ChangeError> {
        self.change(move |transaction| {
            require(transaction, &environment)?;
            forget(transaction, &environment, &namespace)?;
            Ok::<_, ChangeError>(())
        })
        .await
    }

    /// Records that the create hooks of the namespace have succeeded, and that `resources` are
    /// no longer new. Another one can have been created while the hooks ran, and stays new. It
    /// fails when there is no such environment.
    pub async fn finish_hooks(
        &self,
        environment: String,
        namespace: String,
        resources: Vec<ResourceName>,
    ) -> Result<(), ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            require(transaction, &environment)?;
            transaction.execute(
                "INSERT INTO finished_hooks (environment, namespace) VALUES (?1, ?2)
                 ON CONFLICT DO NOTHING",
                [&environment, &namespace],
            )?;
            Resources::new(transaction, &vault, &environment).set_known(&resources)
        })
        .await
    }
}

fn require(transaction: &Transaction<'_>, environment: &str) -> Result<(), ChangeError> {
    if environment::exists(transaction, environment)? {
        Ok(())
    } else {
        Err(ChangeError::NoEnvironment)
    }
}

/// Makes the create hooks of the namespace due again.
pub(crate) fn forget(
    transaction: &Transaction<'_>,
    environment: &str,
    namespace: &str,
) -> rusqlite::Result<()> {
    transaction.execute(
        "DELETE FROM finished_hooks WHERE environment = ?1 AND namespace = ?2",
        [environment, namespace],
    )?;
    Ok(())
}

/// For an environment that is about to be removed.
pub(crate) fn forget_all_of(
    transaction: &Transaction<'_>,
    environment: &str,
) -> rusqlite::Result<()> {
    transaction.execute(
        "DELETE FROM finished_hooks WHERE environment = ?1",
        [environment],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wtctl_model::{ResourceRecord, SettingsHash, Uses};

    use super::*;
    use crate::testing::open;

    fn name(namespace: &str, name: &str) -> ResourceName {
        ResourceName {
            namespace: namespace.to_owned(),
            name: name.to_owned(),
        }
    }

    #[tokio::test]
    async fn hooks_are_finished_until_a_resource_of_their_namespace_is_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        let settings = SettingsHash {
            form: 1,
            hash: "a".to_owned(),
        };
        let record = async |name: &ResourceName| {
            let record = ResourceRecord {
                name: name.clone(),
                kind: "postgres".to_owned(),
                details: json!({}),
                uses: Uses::default(),
                settings: settings.clone(),
            };
            let recorded = registry.record_resource(id.clone(), record, Vec::new(), Vec::new());
            recorded.await.unwrap();
        };
        let finish = async |namespace: &str, known: &[&ResourceName]| {
            let known = known.iter().copied().cloned().collect();
            let finished = registry.finish_hooks(id.clone(), namespace.to_owned(), known);
            finished.await.unwrap();
        };
        let finished = async || registry.finished_hooks(id.clone()).await.unwrap();
        let new = async || {
            let listed = registry.resources(id.clone()).await.unwrap().into_iter();
            let new = listed.filter(|listed| listed.is_new);
            new.map(|listed| listed.record.name).collect::<Vec<_>>()
        };

        let [dev, test, web] = [name("api", "dev"), name("api", "test"), name("web", "dev")];
        for resource in [&dev, &test, &web] {
            record(resource).await;
        }
        assert_eq!(finished().await, [""; 0]);
        // `test` was created while the hooks ran, so they did not know of it.
        finish("web", &[&web]).await;
        finish("api", &[&dev]).await;
        assert_eq!(finished().await, ["api", "web"]);
        assert_eq!(new().await, std::slice::from_ref(&test));

        // Another password makes nothing new, and neither does creating it to the end.
        let renewed =
            registry.update_resource(id.clone(), dev.clone(), settings.clone(), Vec::new());
        assert!(renewed.await.unwrap());
        assert!(
            registry
                .finish_resource(id.clone(), dev.clone())
                .await
                .unwrap()
        );
        assert_eq!(new().await, std::slice::from_ref(&test));

        record(&dev).await;
        assert_eq!(new().await, [dev.clone(), test.clone()]);
        assert_eq!(finished().await, ["web"]);
        // They stay due, although nothing is new any more.
        for resource in [&dev, &test] {
            let forgotten = registry.forget_resource(id.clone(), resource.clone());
            forgotten.await.unwrap();
        }
        assert_eq!(finished().await, ["web"]);

        let resources = registry.read_resources(id.clone()).await.unwrap();
        let resources = resources.into_iter().map(|stored| stored.record).collect();
        let removed = registry.remove_environment(id.clone(), resources).await;
        removed.unwrap();
        let rows = registry.change(|transaction| {
            transaction.query_row("SELECT count(*) FROM finished_hooks", [], |row| row.get(0))
        });
        let rows: Result<u32, ChangeError> = rows.await;
        assert_eq!(rows.unwrap(), 0);
        let gone = registry.finished_hooks(id.clone()).await;
        assert!(matches!(gone, Err(ChangeError::NoEnvironment)), "{gone:?}");
    }
}
