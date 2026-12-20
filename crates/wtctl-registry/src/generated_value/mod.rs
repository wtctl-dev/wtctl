//! The values that wtctl makes up for environments: when one is made, kept or
//! replaced.
//!
//! How a value is made and destroyed is up to `handler`, and how it is kept is up
//! to `store`.

mod handler;
mod store;

use rusqlite::Transaction;
use wtctl_model::{GeneratedValue, WantedValue};

use crate::{ChangeError, Registry, environment};
use handler::{Context, handler};
use store::{Name, Store, Stored};

impl Registry {
    /// Makes the values that the environment does not have, replaces those that
    /// another generator has made, and returns all that are wanted. There is
    /// nothing to return when there is no such environment.
    pub async fn make_values(
        &self,
        environment: String,
        wanted: Vec<WantedValue>,
    ) -> Result<Option<Vec<GeneratedValue>>, ChangeError> {
        self.change(move |transaction| {
            if environment::exists(transaction, &environment)? {
                make(&Store::new(transaction), &environment, wanted).map(Some)
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// Every value that the environment has, sorted by namespace and variable.
    pub async fn values(&self, environment: String) -> Result<Vec<GeneratedValue>, ChangeError> {
        let stored = self
            .change(move |transaction| Store::new(transaction).read(&environment))
            .await?;
        Ok(stored.into_iter().map(generated).collect())
    }
}

/// Destroys every value that the environment has.
pub(crate) fn destroy_all(
    transaction: &Transaction<'_>,
    environment: &str,
) -> Result<(), ChangeError> {
    let store = Store::new(transaction);
    for (name, stored) in store.read(environment)? {
        handler(stored.generator).destroy(&Context {
            environment,
            name: &name,
            store: &store,
        })?;
    }
    Ok(())
}

fn make(
    store: &Store<'_>,
    environment: &str,
    wanted: Vec<WantedValue>,
) -> Result<Vec<GeneratedValue>, ChangeError> {
    let mut stored = store.read(environment)?;
    let mut values = Vec::new();
    let mut missing = Vec::new();
    for WantedValue {
        namespace,
        variable,
        generator,
    } in wanted
    {
        let name = Name {
            namespace,
            variable,
        };
        match stored.remove(&name) {
            Some(kept) if kept.generator == generator => values.push(generated((name, kept))),
            replaced => {
                if let Some(old) = &replaced {
                    handler(old.generator).destroy(&Context {
                        environment,
                        name: &name,
                        store,
                    })?;
                }
                missing.push((name, generator, replaced));
            }
        }
    }

    // Only now, so that what was given back can be taken again.
    for (name, generator, replaced) in missing {
        let context = Context {
            environment,
            name: &name,
            store,
        };
        let handler = handler(generator);
        let value = match replaced {
            // To another kind, the old value means nothing.
            Some(old) if old.generator.kind() == generator.kind() => {
                handler.renew(&context, &old.value)?
            }
            _ => handler.create(&context)?,
        };
        let made = Stored { generator, value };
        store.insert(environment, &name, &made)?;
        values.push(generated((name, made)));
    }
    Ok(values)
}

fn generated((name, stored): (Name, Stored)) -> GeneratedValue {
    GeneratedValue {
        namespace: name.namespace,
        variable: name.variable,
        generator: stored.generator,
        value: stored.value,
    }
}

#[cfg(test)]
mod tests {
    use wtctl_model::{Generator, PortRange};

    use super::handler::take_ports;
    use super::*;

    const APP: &str = "w8n3r6ty";

    struct Sandbox {
        _dir: tempfile::TempDir,
        registry: Registry,
    }

    impl Sandbox {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let registry = Registry::open(dir.path().join("wtctl.db")).await.unwrap();
            Self {
                _dir: dir,
                registry,
            }
        }

        async fn environment(&self, attempt: &str) -> String {
            let created = self.registry.create_environment(APP, attempt).await;
            created.unwrap()
        }

        /// Asks for ports of these ranges, for the variables `P0`, `P1` and so on.
        async fn make(
            &self,
            environment: &str,
            ranges: &[PortRange],
        ) -> Result<Vec<u16>, ChangeError> {
            let wanted = ranges.iter().enumerate().map(|(i, range)| WantedValue {
                namespace: "app".to_owned(),
                variable: format!("P{i}"),
                generator: Generator::Port { range: *range },
            });
            let made = self
                .registry
                .make_values(environment.to_owned(), wanted.collect())
                .await?;
            let mut made = made.unwrap();
            made.sort_by(|a, b| a.variable.cmp(&b.variable));
            Ok(made.iter().map(|v| v.value.parse().unwrap()).collect())
        }

        async fn ports(&self, environment: &str) -> Vec<String> {
            let values = self.registry.values(environment.to_owned()).await.unwrap();
            values.into_iter().map(|v| v.value).collect()
        }
    }

    #[tokio::test]
    async fn a_value_is_made_once_for_each_environment() {
        let sandbox = Sandbox::new().await;
        let [one, two] = [
            sandbox.environment("1").await,
            sandbox.environment("2").await,
        ];
        let ranges = [PortRange::Common, PortRange::Web, PortRange::Database];

        let ports = sandbox.make(&one, &ranges[..2]).await.unwrap();
        let more = sandbox.make(&one, &ranges).await.unwrap();
        assert_eq!(more[..2], ports);
        assert!((26000..30000).contains(&more[0]), "{more:?}");
        assert!((20000..24000).contains(&more[1]), "{more:?}");
        assert!((24000..26000).contains(&more[2]), "{more:?}");

        let others = sandbox.make(&two, &ranges).await.unwrap();
        assert!(others.iter().all(|port| !more.contains(port)));

        // What is no longer asked for stays.
        assert_eq!(sandbox.make(&one, &[]).await.unwrap(), [0; 0]);
        assert_eq!(sandbox.make(&one, &ranges).await.unwrap(), more);
    }

    #[tokio::test]
    async fn another_range_gives_another_port() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let before = [PortRange::Common, PortRange::Common];
        let before = sandbox.make(&id, &before).await.unwrap();

        let after = [PortRange::Web, PortRange::Common];
        let after = sandbox.make(&id, &after).await.unwrap();
        assert!((20000..24000).contains(&after[0]), "{after:?}");
        assert_eq!(after[1], before[1]);
        // The old one is nobody's any more.
        let recorded = sandbox.ports(&id).await;
        assert_eq!(recorded, [after[0], after[1]].map(|port| port.to_string()));
    }

    #[tokio::test]
    async fn a_port_from_the_common_range_stays_when_its_own_has_room_again() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let full = take_ports(&sandbox.registry, 20000..24000).await;

        let port = sandbox.make(&id, &[PortRange::Web]).await.unwrap();
        assert!((26000..30000).contains(&port[0]), "{port:?}");
        sandbox.registry.remove_environment(full).await.unwrap();
        let again = sandbox.make(&id, &[PortRange::Web]).await.unwrap();
        assert_eq!(again, port);
    }

    #[tokio::test]
    async fn without_a_free_port_nothing_is_changed() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        sandbox.make(&id, &[PortRange::Common]).await.unwrap();
        let before = sandbox.ports(&id).await;
        take_ports(&sandbox.registry, 26000..30000).await;

        // The first gives its port back, the second is new, and the third takes
        // what the first gave back. So only the last one fails.
        let wanted = [
            PortRange::Web,
            PortRange::Web,
            PortRange::Common,
            PortRange::Common,
        ];
        let failed = sandbox.make(&id, &wanted).await;
        assert!(matches!(failed, Err(ChangeError::NoFreePort)), "{failed:?}");
        assert_eq!(sandbox.ports(&id).await, before);
    }

    #[tokio::test]
    async fn values_go_with_their_environment() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        sandbox.make(&id, &[PortRange::Web]).await.unwrap();
        // No code can remove an environment and pass over its values.
        let passed_over = sandbox
            .registry
            .change(|transaction| transaction.execute("DELETE FROM environment", []));
        assert!(passed_over.await.is_err());

        sandbox
            .registry
            .remove_environment(id.clone())
            .await
            .unwrap();
        assert_eq!(sandbox.ports(&id).await, [""; 0]);
        let made = sandbox.registry.make_values(id, Vec::new()).await.unwrap();
        assert_eq!(made, None);
    }
}
