//! The values that wtctl makes up for environments: when one is made, kept or
//! replaced.
//!
//! How a value is made and destroyed is up to `handler`, and how it is kept is up
//! to `store`. The vault encrypts those that are secret.

mod handler;
mod store;

use std::collections::BTreeMap;
use std::sync::Arc;

use rusqlite::Transaction;
use wtctl_model::{
    GeneratedValue, Generator, ListedValue, ResourceName, Rotation, Scope, StoredResourceValue,
    ValueOwner, WantedResourceValue, WantedValue,
};

use crate::vault::Vault;
use crate::{ChangeError, Registry, environment};
#[cfg(test)]
pub(crate) use handler::take_ports;
use handler::{Context, handler};
use store::{Kept, Store, Stored, place};

/// What came of a request for values.
#[derive(Debug, PartialEq, Eq)]
pub struct MadeValues<T> {
    /// All that are wanted, in the order in which they were asked for.
    pub values: Vec<T>,
    /// How many of them were made again, because the secret that was there could not
    /// be decrypted.
    pub lost: usize,
}

/// The values of variables. It leaves those of resources alone.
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
    ) -> Result<Option<MadeValues<GeneratedValue>>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            if environment::record_use(transaction, &environment, path.as_deref())? {
                let values = Values::new(transaction, &vault, &environment);
                values.make_for_variables(wanted).map(Some)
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
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            if environment::record_use(transaction, &environment, None)? {
                let values = Values::new(transaction, &vault, &environment);
                values.rotate(wanted, &scope).map(Some)
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// Every value that the environment has, sorted by namespace and variable, but
    /// of a secret only that it is there. It counts as a use of the environment.
    pub async fn values(&self, environment: String) -> Result<Vec<ListedValue>, ChangeError> {
        let stored = self
            .change(move |transaction| {
                environment::record_use(transaction, &environment, None)?;
                Store::new(transaction).read(&environment)
            })
            .await?;
        let listed = stored.into_iter().filter_map(|(owner, stored)| {
            Some(ListedValue {
                variable: owner.into_variable()?,
                generator: stored.generator,
                value: match stored.value {
                    Kept::Plain(value) => Some(value),
                    Kept::Sealed(_) => None,
                },
            })
        });
        Ok(listed.collect())
    }
}

/// A value that is asked for.
struct Wanted {
    owner: ValueOwner,
    generator: Generator,
}

/// The values of one environment, as one change sees them.
pub(crate) struct Values<'a> {
    environment: &'a str,
    vault: &'a Vault,
    store: Store<'a>,
}

impl<'a> Values<'a> {
    pub(crate) const fn new(
        transaction: &'a Transaction<'a>,
        vault: &'a Vault,
        environment: &'a str,
    ) -> Self {
        Self {
            environment,
            vault,
            store: Store::new(transaction),
        }
    }

    pub(crate) fn destroy_all(&self) -> Result<(), ChangeError> {
        for (owner, stored) in self.store.read(self.environment)? {
            self.destroy(&owner, &stored)?;
        }
        Ok(())
    }

    /// Destroys the values of the resource, but not those that are `kept`.
    pub(crate) fn destroy_of(
        &self,
        resource: &ResourceName,
        kept: &[WantedResourceValue],
    ) -> Result<(), ChangeError> {
        for (owner, stored) in self.store.read(self.environment)? {
            if let ValueOwner::Resource {
                resource: of,
                value,
            } = &owner
                && of == resource
                && kept.iter().all(|kept| kept.name != *value)
            {
                self.destroy(&owner, &stored)?;
            }
        }
        Ok(())
    }

    /// The values of each resource that has any.
    pub(crate) fn of_resources(
        &self,
    ) -> Result<BTreeMap<ResourceName, Vec<StoredResourceValue>>, ChangeError> {
        let mut values = BTreeMap::<_, Vec<_>>::new();
        for (owner, stored) in self.store.read(self.environment)? {
            if let ValueOwner::Resource { resource, value } = &owner {
                let value = StoredResourceValue {
                    name: value.clone(),
                    text: self.text(&owner, &stored.value).map(Into::into),
                };
                values.entry(resource.clone()).or_default().push(value);
            }
        }
        Ok(values)
    }

    /// Makes the values of the resource that are missing, and those that the generator
    /// asked for did not make. Its other values are destroyed.
    pub(crate) fn make_for_resource(
        &self,
        resource: &ResourceName,
        wanted: Vec<WantedResourceValue>,
    ) -> Result<MadeValues<StoredResourceValue>, ChangeError> {
        self.destroy_of(resource, &wanted)?;
        let asked: Vec<_> = wanted
            .iter()
            .map(|WantedResourceValue { name, generator }| Wanted {
                owner: ValueOwner::Resource {
                    resource: resource.clone(),
                    value: name.clone(),
                },
                generator: *generator,
            })
            .collect();
        let MadeValues { values, lost } = self.make(&asked)?;
        let values = wanted.into_iter().zip(values);
        let values = values.map(|(wanted, text)| StoredResourceValue {
            name: wanted.name,
            text: Some(text.into()),
        });
        Ok(MadeValues {
            values: values.collect(),
            lost,
        })
    }

    fn make_for_variables(
        &self,
        wanted: Vec<WantedValue>,
    ) -> Result<MadeValues<GeneratedValue>, ChangeError> {
        let asked: Vec<_> = wanted
            .iter()
            .map(|wanted| Wanted {
                owner: ValueOwner::Variable(wanted.variable.clone()),
                generator: wanted.generator,
            })
            .collect();
        let MadeValues { values, lost } = self.make(&asked)?;
        let values = wanted.into_iter().zip(values);
        let values = values.map(|(wanted, value)| GeneratedValue {
            variable: wanted.variable,
            generator: wanted.generator,
            value,
        });
        Ok(MadeValues {
            values: values.collect(),
            lost,
        })
    }

    /// Makes the values that are missing, and those that another generator has made or
    /// that cannot be decrypted.
    fn make(&self, wanted: &[Wanted]) -> Result<MadeValues<String>, ChangeError> {
        /// What there is of a value before any is made.
        enum Found {
            Usable(String),
            /// It has to be made. The one that it replaces is destroyed.
            Missing {
                replaced: Option<Stored>,
            },
        }

        let mut stored = self.store.read(self.environment)?;
        let mut found = Vec::new();
        let mut lost = 0;
        for Wanted { owner, generator } in wanted {
            let old = stored.remove(owner);
            if let Some(old) = &old {
                if old.generator == *generator {
                    if let Some(text) = self.text(owner, &old.value) {
                        found.push(Found::Usable(text));
                        continue;
                    }
                    lost += 1;
                }
                self.destroy(owner, old)?;
            }
            found.push(Found::Missing { replaced: old });
        }

        // Only now, so that what was given back can be taken again.
        let values = wanted.iter().zip(found).map(|(wanted, found)| match found {
            Found::Usable(text) => Ok(text),
            Found::Missing { replaced } => {
                self.create(&wanted.owner, wanted.generator, replaced.as_ref())
            }
        });
        Ok(MadeValues {
            values: values.collect::<Result<_, _>>()?,
            lost,
        })
    }

    fn rotate(&self, wanted: Vec<WantedValue>, scope: &Scope) -> Result<Rotation, ChangeError> {
        let mut old = self.store.read(self.environment)?;
        old.retain(|owner, _| matches!(owner, ValueOwner::Variable(name) if scope.holds(name)));
        // All of them come first, so that what was given back can be taken again.
        for (owner, stored) in &old {
            self.destroy(owner, stored)?;
        }

        let mut rotated = Vec::new();
        for WantedValue {
            variable,
            generator,
        } in wanted
        {
            if scope.holds(&variable) {
                let owner = ValueOwner::Variable(variable.clone());
                self.create(&owner, generator, old.remove(&owner).as_ref())?;
                rotated.push(variable);
            }
        }
        let removed = old.into_keys().filter_map(ValueOwner::into_variable);
        Ok(Rotation {
            rotated,
            removed: removed.collect(),
        })
    }

    /// Makes a value, stores it and returns it. `replaced` is the one that the
    /// owner had before, which is destroyed by then.
    fn create(
        &self,
        owner: &ValueOwner,
        generator: Generator,
        replaced: Option<&Stored>,
    ) -> Result<String, ChangeError> {
        let context = self.context(owner);
        let handler = handler(generator);
        let old = replaced
            // To another kind, the old value means nothing.
            .filter(|old| old.generator.kind() == generator.kind())
            .and_then(|old| self.text(owner, &old.value));
        let value = match old {
            Some(old) => handler.renew(&context, &old)?,
            None => handler.create(&context)?,
        };
        let kept = if generator.is_secret() {
            Kept::Sealed(self.vault.seal(&value, &place(self.environment, owner))?)
        } else {
            Kept::Plain(value.clone())
        };
        let made = Stored {
            generator,
            value: kept,
        };
        self.store.insert(self.environment, owner, &made)?;
        Ok(value)
    }

    /// There is none when it is a secret that cannot be decrypted.
    fn text(&self, owner: &ValueOwner, value: &Kept) -> Option<String> {
        match value {
            Kept::Plain(value) => Some(value.clone()),
            Kept::Sealed(sealed) => self.vault.unseal(sealed, &place(self.environment, owner)),
        }
    }

    fn destroy(&self, owner: &ValueOwner, stored: &Stored) -> Result<(), ChangeError> {
        handler(stored.generator).destroy(&self.context(owner))
    }

    fn context<'b>(&'b self, owner: &'b ValueOwner) -> Context<'b> {
        Context {
            environment: self.environment,
            owner,
            store: &self.store,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::net::TcpListener;

    use wtctl_model::{PortRange, TextLength, VariableName};

    use super::*;
    use crate::testing::open;

    const APP: &str = "w8n3r6ty";

    struct Sandbox {
        dir: tempfile::TempDir,
        registry: Registry,
    }

    impl Sandbox {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let registry = open(dir.path()).await;
            Self { dir, registry }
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
            let mut made = made.unwrap().values;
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
            values.into_iter().map(|v| v.value.unwrap()).collect()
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
                    secret: false,
                },
            };
            let made = sandbox.registry.make_values(id.clone(), vec![wanted], None);
            let [made] = made.await.unwrap().unwrap().values.try_into().unwrap();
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
    async fn a_secret_is_stored_encrypted_and_lost_only_with_its_key() {
        let mut sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let texts_and_port = async |sandbox: &Sandbox, secret: bool| {
            let text = |i, secret| WantedValue {
                variable: variable(i),
                generator: Generator::Text {
                    length: TextLength::default(),
                    secret,
                },
            };
            let mut wanted = vec![text(0, secret), text(1, false)];
            wanted.extend(self::wanted(&[PortRange::Common; 3]).pop());
            let made = sandbox.registry.make_values(id.clone(), wanted, None);
            let MadeValues { mut values, lost } = made.await.unwrap().unwrap();
            values.sort_by(|a, b| a.variable.cmp(&b.variable));
            let values: Vec<_> = values.into_iter().map(|v| v.value).collect();
            (values, lost)
        };
        let [database, key] = ["wtctl.db", "vault.key"].map(|name| sandbox.dir.path().join(name));
        let is_in_database = |text: &str| {
            let content = fs::read(&database).unwrap();
            content.windows(text.len()).any(|w| w == text.as_bytes())
        };

        let (plain, _) = texts_and_port(&sandbox, false).await;
        let (made, lost) = texts_and_port(&sandbox, true).await;
        assert_ne!(made[0], plain[0]);
        assert_eq!((&made[1..], lost), (&plain[1..], 0));
        assert!(!is_in_database(&made[0]) && is_in_database(&made[1]));
        let listed = sandbox.registry.values(id.clone()).await.unwrap();
        let listed: Vec<_> = listed.into_iter().map(|v| v.value).collect();
        assert_eq!(listed, [None, Some(made[1].clone()), Some(made[2].clone())]);

        // Without its key, it stays as it is until somebody needs it.
        let right_key = fs::read(&key).unwrap();
        fs::remove_file(&key).unwrap();
        sandbox.registry = open(sandbox.dir.path()).await;
        assert!(sandbox.registry.has_new_key());
        fs::write(&key, &right_key).unwrap();
        sandbox.registry = open(sandbox.dir.path()).await;
        assert!(!sandbox.registry.has_new_key());
        assert_eq!(texts_and_port(&sandbox, true).await, (made.clone(), 0));

        fs::remove_file(&key).unwrap();
        sandbox.registry = open(sandbox.dir.path()).await;
        let (again, lost) = texts_and_port(&sandbox, true).await;
        assert_ne!(again[0], made[0]);
        assert_eq!((&again[1..], lost), (&made[1..], 1));
        assert_eq!(texts_and_port(&sandbox, true).await, (again, 0));
    }

    #[tokio::test]
    async fn nothing_of_a_secret_is_left_when_it_is_replaced_or_removed() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let wanted = vec![WantedValue {
            variable: variable(0),
            generator: Generator::Text {
                length: TextLength::default(),
                secret: true,
            },
        }];
        let registry = &sandbox.registry;
        let sealed = async || {
            let read = registry.change(|transaction| {
                transaction.query_row("SELECT sealed FROM generated_value", [], |row| {
                    row.get::<_, Vec<u8>>(0)
                })
            });
            read.await.unwrap()
        };
        let is_in_database = |bytes: &[u8]| {
            let content = fs::read(sandbox.dir.path().join("wtctl.db")).unwrap();
            content.windows(bytes.len()).any(|found| found == bytes)
        };

        let made = registry.make_values(id.clone(), wanted.clone(), None);
        made.await.unwrap();
        let first = sealed().await;
        assert!(is_in_database(&first));

        let rotation = registry.rotate_values(id.clone(), wanted, Scope::Environment);
        rotation.await.unwrap();
        let second = sealed().await;
        assert!(!is_in_database(&first) && is_in_database(&second));

        registry.remove_environment(id, Vec::new()).await.unwrap();
        assert!(!is_in_database(&second));
    }

    #[tokio::test]
    async fn a_port_from_the_common_range_stays_when_its_own_has_room_again() {
        let sandbox = Sandbox::new().await;
        let id = sandbox.environment("1").await;
        let full = take_ports(&sandbox.registry, 20000..24000).await;

        let port = sandbox.make(&id, &[PortRange::Web]).await.unwrap();
        assert!((26000..30000).contains(&port[0]), "{port:?}");
        sandbox
            .registry
            .remove_environment(full, Vec::new())
            .await
            .unwrap();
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
            .remove_environment(id.clone(), Vec::new())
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
