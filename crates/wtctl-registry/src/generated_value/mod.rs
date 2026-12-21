//! The values that wtctl makes up for environments: when one is made, kept or
//! replaced.
//!
//! How a value is made and destroyed is up to `handler`, and how it is kept is up
//! to `store`.

mod handler;
mod store;

use rusqlite::Transaction;
use wtctl_model::{GeneratedValue, Generator, Rotation, Scope, VariableName, WantedValue};

use crate::{ChangeError, Registry, environment};
use handler::{Context, handler};
use store::{Store, Stored};

impl Registry {
    /// Makes the values that the environment does not have, replaces those that
    /// another generator has made, and returns all that are wanted. There is
    /// nothing to return when there is no such environment.
    ///
    /// It counts as a use of the environment. `path` is the root of the worktree,
    /// when the command is `attach`.
    pub async fn make_values(
        &self,
        environment: String,
        wanted: Vec<WantedValue>,
        path: Option<String>,
    ) -> Result<Option<Vec<GeneratedValue>>, ChangeError> {
        self.change(move |transaction| {
            if environment::record_use(transaction, &environment, path.as_deref())? {
                let values = Values::new(transaction, &environment);
                values.make(wanted).map(Some)
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// Destroys the values that the environment has, and makes new ones for those
    /// that are wanted. It does not touch what is outside the scope.
    /// There is nothing to return when there is no such environment. It counts as
    /// a use of the environment.
    pub async fn rotate_values(
        &self,
        environment: String,
        wanted: Vec<WantedValue>,
        scope: Scope,
    ) -> Result<Option<Rotation>, ChangeError> {
        self.change(move |transaction| {
            if environment::record_use(transaction, &environment, None)? {
                let values = Values::new(transaction, &environment);
                values.rotate(wanted, &scope).map(Some)
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// Every value that the environment has, sorted by namespace and variable. It
    /// counts as a use of the environment.
    pub async fn values(&self, environment: String) -> Result<Vec<GeneratedValue>, ChangeError> {
        let stored = self
            .change(move |transaction| {
                environment::record_use(transaction, &environment, None)?;
                Store::new(transaction).read(&environment)
            })
            .await?;
        Ok(stored.into_iter().map(generated).collect())
    }
}

/// The values of one environment, as one change sees them.
pub(crate) struct Values<'a> {
    environment: &'a str,
    store: Store<'a>,
}

impl<'a> Values<'a> {
    pub(crate) const fn new(transaction: &'a Transaction<'a>, environment: &'a str) -> Self {
        Self {
            environment,
            store: Store::new(transaction),
        }
    }

    pub(crate) fn destroy_all(&self) -> Result<(), ChangeError> {
        for (name, stored) in self.store.read(self.environment)? {
            self.destroy(&name, &stored)?;
        }
        Ok(())
    }

    fn make(&self, wanted: Vec<WantedValue>) -> Result<Vec<GeneratedValue>, ChangeError> {
        let mut stored = self.store.read(self.environment)?;
        let mut values = Vec::new();
        let mut missing = Vec::new();
        for WantedValue {
            variable: name,
            generator,
        } in wanted
        {
            match stored.remove(&name) {
                Some(kept) if kept.generator == generator => values.push(generated((name, kept))),
                replaced => {
                    if let Some(old) = &replaced {
                        self.destroy(&name, old)?;
                    }
                    missing.push((name, generator, replaced));
                }
            }
        }

        // Only now, so that what was given back can be taken again.
        for (name, generator, replaced) in missing {
            let made = self.create(&name, generator, replaced.as_ref())?;
            values.push(generated((name, made)));
        }
        Ok(values)
    }

    fn rotate(&self, wanted: Vec<WantedValue>, scope: &Scope) -> Result<Rotation, ChangeError> {
        let mut old = self.store.read(self.environment)?;
        old.retain(|name, _| scope.holds(name));
        // All of them come first, so that what was given back can be taken again.
        for (name, stored) in &old {
            self.destroy(name, stored)?;
        }

        let mut rotated = Vec::new();
        for WantedValue {
            variable: name,
            generator,
        } in wanted
        {
            if scope.holds(&name) {
                self.create(&name, generator, old.remove(&name).as_ref())?;
                rotated.push(name);
            }
        }
        Ok(Rotation {
            rotated,
            removed: old.into_keys().collect(),
        })
    }

    /// Makes a value and stores it. `replaced` is the one that the variable had
    /// before, which is destroyed by then.
    fn create(
        &self,
        name: &VariableName,
        generator: Generator,
        replaced: Option<&Stored>,
    ) -> Result<Stored, ChangeError> {
        let context = self.context(name);
        let handler = handler(generator);
        let value = match replaced {
            // To another kind, the old value means nothing.
            Some(old) if old.generator.kind() == generator.kind() => {
                handler.renew(&context, &old.value)?
            }
            _ => handler.create(&context)?,
        };
        let made = Stored { generator, value };
        self.store.insert(self.environment, name, &made)?;
        Ok(made)
    }

    fn destroy(&self, name: &VariableName, stored: &Stored) -> Result<(), ChangeError> {
        handler(stored.generator).destroy(&self.context(name))
    }

    fn context<'b>(&'b self, name: &'b VariableName) -> Context<'b> {
        Context {
            environment: self.environment,
            name,
            store: &self.store,
        }
    }
}

fn generated((variable, stored): (VariableName, Stored)) -> GeneratedValue {
    GeneratedValue {
        variable,
        generator: stored.generator,
        value: stored.value,
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use wtctl_model::{PortRange, TextLength};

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
            let created = self.registry.create_environment(APP, attempt, "/w").await;
            created.unwrap()
        }

        async fn make(
            &self,
            environment: &str,
            ranges: &[PortRange],
        ) -> Result<Vec<u16>, ChangeError> {
            let made = self
                .registry
                .make_values(environment.to_owned(), wanted(ranges), None)
                .await?;
            let mut made = made.unwrap();
            made.sort_by(|a, b| a.variable.cmp(&b.variable));
            Ok(made.iter().map(|v| v.value.parse().unwrap()).collect())
        }

        async fn rotate(
            &self,
            environment: &str,
            ranges: &[PortRange],
            scope: Scope,
        ) -> Result<Rotation, ChangeError> {
            let rotated = self
                .registry
                .rotate_values(environment.to_owned(), wanted(ranges), scope)
                .await?;
            Ok(rotated.unwrap())
        }

        async fn ports(&self, environment: &str) -> Vec<String> {
            let values = self.registry.values(environment.to_owned()).await.unwrap();
            values.into_iter().map(|v| v.value).collect()
        }
    }

    fn variable(i: usize) -> VariableName {
        VariableName {
            namespace: "app".to_owned(),
            name: format!("P{i}"),
        }
    }

    /// Ports of these ranges, for the variables `P0`, `P1` and so on.
    fn wanted(ranges: &[PortRange]) -> Vec<WantedValue> {
        let ranges = ranges.iter().enumerate();
        ranges
            .map(|(i, range)| WantedValue {
                variable: variable(i),
                generator: Generator::Port { range: *range },
            })
            .collect()
    }

    /// Uses a port, so that it is not given again.
    fn listen(port: &str) -> TcpListener {
        TcpListener::bind(format!("127.0.0.1:{port}")).unwrap()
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
    async fn another_kind_or_length_gives_another_value() {
        let sandbox = Sandbox::new().await;
        let [id, other] = [
            sandbox.environment("1").await,
            sandbox.environment("2").await,
        ];
        let port = sandbox.make(&id, &[PortRange::Common]).await.unwrap();
        take_ports(&sandbox.registry, 26000..30000).await;
        let text = async |length: &str| {
            let wanted = WantedValue {
                variable: variable(0),
                generator: Generator::Text {
                    length: TextLength::parse(length).unwrap(),
                },
            };
            let made = sandbox.registry.make_values(id.clone(), vec![wanted], None);
            let [made] = made.await.unwrap().unwrap().try_into().unwrap();
            made.value
        };

        let first = text("32").await;
        assert_eq!(first.len(), 32);
        // Every other one is taken.
        let freed = sandbox.make(&other, &[PortRange::Common]).await.unwrap();
        assert_eq!(freed, port);

        assert_eq!(text("32").await, first);
        let longer = text("64").await;
        assert_eq!(longer.len(), 64);
        assert!(!longer.starts_with(&first));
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
    async fn rotating_replaces_what_is_wanted_and_removes_the_rest() {
        let sandbox = Sandbox::new().await;
        let [id, other] = [
            sandbox.environment("1").await,
            sandbox.environment("2").await,
        ];
        let ranges = [PortRange::Common, PortRange::Web, PortRange::Common];
        for id in [&id, &other] {
            sandbox.make(id, &ranges).await.unwrap();
        }
        let before = sandbox.ports(&id).await;
        let of_other = sandbox.ports(&other).await;
        let _used = [listen(&before[0]), listen(&before[1])];

        let rotation = sandbox
            .rotate(&id, &ranges[..2], Scope::Environment)
            .await
            .unwrap();
        let expected = Rotation {
            rotated: vec![variable(0), variable(1)],
            removed: vec![variable(2)],
        };
        assert_eq!(rotation, expected);
        let after = sandbox.ports(&id).await;
        assert_eq!(after.len(), 2);
        assert_ne!(after[0], before[0]);
        assert_ne!(after[1], before[1]);
        assert_eq!(sandbox.ports(&other).await, of_other);
    }

    #[tokio::test]
    async fn rotating_one_value_leaves_the_others_alone() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let ranges = [PortRange::Common; 4];
        sandbox.make(&id, &ranges[..3]).await.unwrap();
        let before = sandbox.ports(&id).await;
        let _used = listen(&before[0]);

        // The last one is missing, and stays so.
        let rotation = sandbox
            .rotate(&id, &ranges, Scope::Variable(variable(0)))
            .await
            .unwrap();
        let expected = Rotation {
            rotated: vec![variable(0)],
            removed: Vec::new(),
        };
        assert_eq!(rotation, expected);
        let after = sandbox.ports(&id).await;
        assert_ne!(after[0], before[0]);
        assert_eq!(after[1..], before[1..]);

        let rotation = sandbox
            .rotate(&id, &ranges[..1], Scope::Variable(variable(2)))
            .await
            .unwrap();
        let expected = Rotation {
            rotated: Vec::new(),
            removed: vec![variable(2)],
        };
        assert_eq!(rotation, expected);
        assert_eq!(sandbox.ports(&id).await, after[..2]);
    }

    #[tokio::test]
    async fn rotating_a_namespace_leaves_the_others_alone() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let port = |namespace: &str, name: &str| WantedValue {
            variable: VariableName {
                namespace: namespace.to_owned(),
                name: name.to_owned(),
            },
            generator: Generator::Port {
                range: PortRange::Common,
            },
        };
        let mut wanted = vec![port("api", "P"), port("web", "OLD"), port("web", "P")];
        let registry = &sandbox.registry;
        let made = registry.make_values(id.clone(), wanted.clone(), None).await;
        made.unwrap();
        let before = sandbox.ports(&id).await;
        let _used = listen(&before[2]);

        let old = wanted.remove(1).variable;
        let web = Scope::Namespace("web".to_owned());
        let rotation = registry.rotate_values(id.clone(), wanted, web).await;
        let expected = Rotation {
            rotated: vec![port("web", "P").variable],
            removed: vec![old],
        };
        assert_eq!(rotation.unwrap(), Some(expected));
        let after = sandbox.ports(&id).await;
        assert_eq!(after.len(), 2);
        assert_eq!(after[0], before[0]);
        assert_ne!(after[1], before[2]);
    }

    #[tokio::test]
    async fn the_last_free_port_is_given_again_unless_a_program_uses_it() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let ranges = [PortRange::Web, PortRange::Common];
        sandbox.make(&id, &ranges).await.unwrap();
        take_ports(&sandbox.registry, 26000..30000).await;
        let before = sandbox.ports(&id).await;

        sandbox
            .rotate(&id, &ranges, Scope::Variable(variable(1)))
            .await
            .unwrap();
        assert_eq!(sandbox.ports(&id).await, before);

        // The first one could be replaced, so only the second one fails.
        let _used = listen(&before[1]);
        let failed = sandbox.rotate(&id, &ranges, Scope::Environment).await;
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
        let made = sandbox
            .registry
            .make_values(id, Vec::new(), None)
            .await
            .unwrap();
        assert_eq!(made, None);
    }
}
