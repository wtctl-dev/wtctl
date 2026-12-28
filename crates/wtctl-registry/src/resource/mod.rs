//! What environments own outside of wtctl, such as databases: what is recorded of each,
//! and what belongs to it.
//!
//! It knows nothing about any kind of resource, and creates and removes none. How the
//! records are kept is up to `store`.

mod store;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rusqlite::Transaction;
use wtctl_model::{
    ListedResource, ResourceName, ResourceRecord, ResourceSecret, ResourceState, SettingsHash,
    StoredResource, StoredResourceValue, ValueOwner, VariableName, WantedResourceValue,
    affected_by,
};

use crate::generated_value::{MadeValues, Values};
use crate::vault::Vault;
use crate::{ChangeError, Registry, environment, hooks};
use store::{Store, place};

/// What came of recording a resource.
#[derive(Debug, PartialEq, Eq)]
pub struct RecordedResource {
    pub resource: StoredResource,
    /// How many of its values were made again, because the secret that was there could
    /// not be decrypted.
    pub lost: usize,
}

impl Registry {
    /// Records that somebody is about to create the resource, makes the values that it
    /// needs and stores its secrets. All of it takes the place of what there was under
    /// its name, but a value that can stay the same does. It fails when there is no such
    /// environment, and counts as a use of it.
    pub async fn record_resource(
        &self,
        environment: String,
        record: ResourceRecord,
        wanted: Vec<WantedResourceValue>,
        secrets: Vec<ResourceSecret>,
    ) -> Result<RecordedResource, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            if environment::record_use(transaction, &environment, None)? {
                // They are due again, also when the resource is gone before they run.
                hooks::forget(transaction, &environment, &record.name.namespace)?;
                Resources::new(transaction, &vault, &environment).record(record, wanted, secrets)
            } else {
                Err(ChangeError::NoEnvironment)
            }
        })
        .await
    }

    /// Stores the hash and the secrets that the config gives by now, and returns whether
    /// there is a record of the resource. All else that is stored of it stays, also a
    /// secret that is not among these.
    pub async fn update_resource(
        &self,
        environment: String,
        resource: ResourceName,
        settings: SettingsHash,
        secrets: Vec<ResourceSecret>,
    ) -> Result<bool, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            Resources::new(transaction, &vault, &environment).update(&resource, &settings, &secrets)
        })
        .await
    }

    /// Records that the resource is ready, and returns whether there is a record of it.
    pub async fn finish_resource(
        &self,
        environment: String,
        resource: ResourceName,
    ) -> Result<bool, ChangeError> {
        self.change(move |transaction| {
            Store::new(transaction).set_state(&environment, &resource, ResourceState::Ready)
        })
        .await
    }

    /// Deletes everything that is recorded of the resource. It succeeds too when there is
    /// nothing.
    pub async fn forget_resource(
        &self,
        environment: String,
        resource: ResourceName,
    ) -> Result<(), ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            Resources::new(transaction, &vault, &environment).forget(&resource)
        })
        .await
    }

    /// Every resource of the environment, sorted by namespace and name.
    pub async fn resources(&self, environment: String) -> Result<Vec<ListedResource>, ChangeError> {
        self.change(move |transaction| Store::new(transaction).read(&environment))
            .await
    }

    /// The same as `resources`, with the values and the secrets of each.
    pub async fn read_resources(
        &self,
        environment: String,
    ) -> Result<Vec<StoredResource>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| Resources::new(transaction, &vault, &environment).read())
            .await
    }
}

/// The resources of one environment, as one change sees them.
pub(crate) struct Resources<'a> {
    environment: &'a str,
    vault: &'a Vault,
    values: Values<'a>,
    store: Store<'a>,
}

impl<'a> Resources<'a> {
    pub(crate) const fn new(
        transaction: &'a Transaction<'a>,
        vault: &'a Vault,
        environment: &'a str,
    ) -> Self {
        Self {
            environment,
            vault,
            values: Values::new(transaction, vault, environment),
            store: Store::new(transaction),
        }
    }

    /// Forgets every resource, for an environment that is about to be removed. It fails
    /// when the record of one is not among the `settled`, whose fate the caller knows. One
    /// that was recorded anew under the same name can be somewhere else.
    pub(crate) fn forget_all(&self, settled: &[ResourceRecord]) -> Result<(), ChangeError> {
        let resources = self.store.read(self.environment)?;
        if resources
            .iter()
            .any(|resource| !settled.contains(&resource.record))
        {
            return Err(ChangeError::HasResources);
        }
        for resource in resources {
            self.forget(&resource.record.name)?;
        }
        Ok(())
    }

    /// Records that the create hooks have succeeded since these were created.
    pub(crate) fn set_known(&self, resources: &[ResourceName]) -> Result<(), ChangeError> {
        for resource in resources {
            self.store.set_known(self.environment, resource)?;
        }
        Ok(())
    }

    /// The variables whose values any of them uses.
    pub(crate) fn used_variables(&self) -> Result<BTreeSet<VariableName>, ChangeError> {
        let resources = self.store.read(self.environment)?.into_iter();
        let used = resources.flat_map(|resource| resource.record.uses.variables);
        Ok(used.collect())
    }

    /// Calls every resource unfinished that needs a new value, now that those of these owners
    /// were replaced, and returns them. One that is still to be created is not among them,
    /// because it gets the new value then.
    pub(crate) fn mark(
        &self,
        replaced: &BTreeSet<ValueOwner>,
    ) -> Result<Vec<ResourceName>, ChangeError> {
        let resources = self.store.read(self.environment)?;
        let affected = affected_by(replaced, &resources.iter().map(|listed| &listed.record));
        let mut marked = Vec::new();
        for ListedResource { record, state, .. } in resources {
            if !affected.contains(&record.name) {
                continue;
            }
            match state {
                ResourceState::Creating => continue,
                ResourceState::Renewing => {}
                ResourceState::Ready => {
                    let state = ResourceState::Renewing;
                    self.store
                        .set_state(self.environment, &record.name, state)?;
                }
            }
            marked.push(record.name);
        }
        Ok(marked)
    }

    fn record(
        &self,
        record: ResourceRecord,
        wanted: Vec<WantedResourceValue>,
        secrets: Vec<ResourceSecret>,
    ) -> Result<RecordedResource, ChangeError> {
        let state = ResourceState::Creating;
        self.store.insert(self.environment, &record, state)?;
        let made = self.values.make_for_resource(&record.name, wanted)?;
        // When it takes the place of a former one, others can still have the values of that.
        self.mark(&made.owners)?;
        let MadeValues { values, lost } = made.outcome;

        self.store.delete_secrets(self.environment, &record.name)?;
        self.store_secrets(&record.name, &secrets)?;
        let secrets = secrets.into_iter().map(|secret| StoredResourceValue {
            name: secret.name,
            text: Some(secret.text),
        });
        Ok(RecordedResource {
            resource: StoredResource {
                record,
                state,
                is_new: true,
                values,
                secrets: secrets.collect(),
            },
            lost,
        })
    }

    fn update(
        &self,
        resource: &ResourceName,
        settings: &SettingsHash,
        secrets: &[ResourceSecret],
    ) -> Result<bool, ChangeError> {
        let is_recorded = self
            .store
            .set_settings(self.environment, resource, settings)?;
        if is_recorded {
            self.store_secrets(resource, secrets)?;
        }
        Ok(is_recorded)
    }

    fn store_secrets(
        &self,
        resource: &ResourceName,
        secrets: &[ResourceSecret],
    ) -> Result<(), ChangeError> {
        for ResourceSecret { name, text } in secrets {
            let place = place(self.environment, resource, name);
            let sealed = self.vault.seal(text.as_str(), &place)?;
            self.store
                .insert_secret(self.environment, resource, name, &sealed)?;
        }
        Ok(())
    }

    fn read(&self) -> Result<Vec<StoredResource>, ChangeError> {
        let mut values = self.values.of_resources()?;
        let mut secrets = BTreeMap::<_, Vec<_>>::new();
        for ((resource, name), sealed) in self.store.secrets(self.environment)? {
            let place = place(self.environment, &resource, &name);
            let text = self.vault.unseal(&sealed, &place).map(Into::into);
            let secret = StoredResourceValue { name, text };
            secrets.entry(resource).or_default().push(secret);
        }

        let resources = self.store.read(self.environment)?.into_iter();
        let resources = resources.map(|listed| {
            let ListedResource {
                record,
                state,
                is_new,
            } = listed;
            StoredResource {
                values: values.remove(&record.name).unwrap_or_default(),
                secrets: secrets.remove(&record.name).unwrap_or_default(),
                record,
                state,
                is_new,
            }
        });
        Ok(resources.collect())
    }

    fn forget(&self, resource: &ResourceName) -> Result<(), ChangeError> {
        self.values.destroy_of(resource, &[])?;
        self.store.delete_secrets(self.environment, resource)?;
        self.store.delete(self.environment, resource)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;
    use wtctl_model::{Generator, InUse, PortRange, Scope, SetName, TextLength, Uses, WantedValue};

    use super::*;
    use crate::generated_value::take_ports;
    use crate::testing::open;

    struct Sandbox {
        dir: tempfile::TempDir,
        registry: Registry,
        environment: String,
    }

    impl Sandbox {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let registry = open(dir.path()).await;
            let environment = registry.create_environment("app", "1", "/w").await;
            Self {
                dir,
                registry,
                environment: environment.unwrap(),
            }
        }

        /// Starts the server again, as far as the registry can tell.
        async fn reopen(&mut self) {
            self.registry = open(self.dir.path()).await;
        }

        async fn record(
            &self,
            record: ResourceRecord,
            wanted: Vec<WantedResourceValue>,
            secrets: Vec<ResourceSecret>,
        ) -> RecordedResource {
            let environment = self.environment.clone();
            let recorded = self
                .registry
                .record_resource(environment, record, wanted, secrets);
            recorded.await.unwrap()
        }

        async fn finish(&self, resource: &str) -> bool {
            let environment = self.environment.clone();
            let finished = self.registry.finish_resource(environment, name(resource));
            finished.await.unwrap()
        }

        async fn forget(&self, resource: &str) {
            let environment = self.environment.clone();
            let forgotten = self.registry.forget_resource(environment, name(resource));
            forgotten.await.unwrap();
        }

        async fn list(&self) -> Vec<ListedResource> {
            let listed = self.registry.resources(self.environment.clone());
            listed.await.unwrap()
        }

        async fn read(&self) -> Vec<StoredResource> {
            let read = self.registry.read_resources(self.environment.clone());
            read.await.unwrap()
        }

        /// Gives the variable `app.PORT` a port, and returns it.
        async fn port_of_variable(&self) -> Result<String, ChangeError> {
            let wanted = WantedValue {
                variable: SetName::default_of("app").variable("PORT"),
                generator: PORT,
            };
            let environment = self.environment.clone();
            let made = self
                .registry
                .make_values(environment, vec![wanted], InUse::Replace, None);
            let [made] = made.await?.unwrap().values.try_into().unwrap();
            Ok(made.value.unwrap())
        }

        async fn rows(&self, table: &'static str) -> u32 {
            let sql = format!("SELECT count(*) FROM {table}");
            let counted = self
                .registry
                .change(move |transaction| transaction.query_row(&sql, [], |row| row.get(0)));
            counted.await.unwrap()
        }

        fn is_in_database(&self, text: &str) -> bool {
            let content = fs::read(self.dir.path().join("wtctl.db")).unwrap();
            content.windows(text.len()).any(|w| w == text.as_bytes())
        }
    }

    const PORT: Generator = Generator::Port {
        range: PortRange::Common,
    };

    /// Parses a name such as `api.dev`.
    fn name(text: &str) -> ResourceName {
        let (namespace, name) = text.split_once('.').unwrap();
        ResourceName {
            namespace: namespace.to_owned(),
            name: name.to_owned(),
        }
    }

    fn record(resource: &str, hash: &str) -> ResourceRecord {
        ResourceRecord {
            name: name(resource),
            kind: "postgres".to_owned(),
            details: json!({ "host": "localhost", "ports": [5432, null] }),
            uses: Uses {
                resources: vec![name("web.pg")],
                variables: vec![SetName::default_of("web").variable("PG_PASSWORD")],
            },
            settings: SettingsHash {
                form: 1,
                hash: hash.to_owned(),
            },
        }
    }

    fn wanted(name: &str, generator: Generator) -> WantedResourceValue {
        WantedResourceValue {
            name: name.to_owned(),
            generator,
        }
    }

    fn password() -> WantedResourceValue {
        let length = TextLength::default();
        wanted(
            "password",
            Generator::Text {
                length,
                secret: true,
            },
        )
    }

    fn secret(name: &str, text: &str) -> ResourceSecret {
        ResourceSecret {
            name: name.to_owned(),
            text: text.to_owned().into(),
        }
    }

    /// Each value as `name=text`.
    fn shown(values: &[StoredResourceValue]) -> Vec<String> {
        let shown = values.iter().map(|StoredResourceValue { name, text }| {
            let text = text.as_ref().map_or("unreadable", |text| text.as_str());
            format!("{name}={text}")
        });
        shown.collect()
    }

    #[tokio::test]
    async fn a_resource_is_unfinished_until_it_is_reported_ready() {
        let mut sandbox = Sandbox::new().await;
        let dev = record("api.dev", "a");
        sandbox.record(dev.clone(), Vec::new(), Vec::new()).await;

        for state in [ResourceState::Creating, ResourceState::Ready] {
            sandbox.reopen().await;
            let listed = ListedResource {
                record: dev.clone(),
                state,
                is_new: true,
            };
            assert_eq!(sandbox.list().await, [listed]);
            assert!(sandbox.finish("api.dev").await);
        }

        // To create it once more makes it unfinished again.
        sandbox.record(dev, Vec::new(), Vec::new()).await;
        assert_eq!(sandbox.list().await[0].state, ResourceState::Creating);
    }

    #[tokio::test]
    async fn recording_again_takes_the_place_of_the_same_name_only() {
        let sandbox = Sandbox::new().await;
        let common = wanted("port", PORT);
        let old = [secret("admin", "one"), secret("dropped", "two")];
        let first = sandbox
            .record(
                record("api.dev", "a"),
                vec![password(), common],
                old.to_vec(),
            )
            .await;
        let other = sandbox
            .record(record("web.dev", "a"), vec![password()], Vec::new())
            .await;
        assert_ne!(first.resource.values[0], other.resource.values[0]);

        let again = sandbox
            .record(
                record("api.dev", "b"),
                vec![password()],
                vec![secret("admin", "three")],
            )
            .await;
        assert_eq!(again.lost, 0);
        assert_eq!(again.resource.record.settings.hash, "b");
        assert_eq!(again.resource.values, first.resource.values[..1]);
        assert_eq!(shown(&again.resource.secrets), ["admin=three"]);
        assert_eq!(sandbox.read().await, [again.resource, other.resource]);
    }

    #[tokio::test]
    async fn an_update_changes_the_hash_and_the_named_secrets_only() {
        let sandbox = Sandbox::new().await;
        let old = vec![secret("admin", "one"), secret("other", "two")];
        let mut expected = sandbox
            .record(record("api.dev", "a"), vec![password()], old)
            .await
            .resource;
        sandbox.finish("api.dev").await;
        let update = async |resource: &str| {
            let environment = sandbox.environment.clone();
            let settings = SettingsHash {
                form: 2,
                hash: "b".to_owned(),
            };
            let secrets = vec![secret("admin", "three")];
            let updated =
                sandbox
                    .registry
                    .update_resource(environment, name(resource), settings, secrets);
            updated.await.unwrap()
        };

        assert!(update("api.dev").await);
        expected.state = ResourceState::Ready;
        expected.record.settings.form = 2;
        expected.record.settings.hash = "b".to_owned();
        expected.secrets[0].text = Some("three".to_owned().into());
        assert_eq!(sandbox.read().await, [expected.clone()]);

        assert!(!update("api.gone").await);
        assert_eq!(sandbox.read().await, [expected]);
    }

    #[tokio::test]
    async fn without_a_free_port_nothing_is_recorded() {
        let sandbox = Sandbox::new().await;
        take_ports(&sandbox.registry, 26000..30000).await;

        let failed = sandbox.registry.record_resource(
            sandbox.environment.clone(),
            record("api.dev", "a"),
            vec![password(), wanted("port", PORT)],
            vec![secret("admin", "one")],
        );
        assert!(matches!(failed.await, Err(ChangeError::NoFreePort)));
        assert_eq!(sandbox.read().await, []);
    }

    #[tokio::test]
    async fn a_resource_and_a_variable_never_have_the_same_port() {
        let sandbox = Sandbox::new().await;
        let record_port = async || {
            let recorded = sandbox.registry.record_resource(
                sandbox.environment.clone(),
                record("api.dev", "a"),
                vec![wanted("port", PORT)],
                Vec::new(),
            );
            Ok::<_, ChangeError>(shown(&recorded.await?.resource.values))
        };

        // Every other port is taken, so each can only get the one that the other has.
        let port = record_port().await.unwrap();
        take_ports(&sandbox.registry, 26000..30000).await;
        let failed = sandbox.port_of_variable().await;
        assert!(matches!(failed, Err(ChangeError::NoFreePort)), "{failed:?}");

        sandbox.forget("api.dev").await;
        let freed = sandbox.port_of_variable().await.unwrap();
        assert_eq!(port, [format!("port={freed}")]);
        let failed = record_port().await;
        assert!(matches!(failed, Err(ChangeError::NoFreePort)), "{failed:?}");
    }

    #[tokio::test]
    async fn the_values_of_variables_and_of_resources_are_apart() {
        let sandbox = Sandbox::new().await;
        // Its value has the namespace and the name of the variable.
        let recorded = sandbox
            .record(
                record("app.dev", "a"),
                vec![wanted("PORT", PORT)],
                Vec::new(),
            )
            .await;
        let port = sandbox.port_of_variable().await.unwrap();

        let id = || sandbox.environment.clone();
        let listed = sandbox.registry.values(id()).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].value.as_ref(), Some(&port));
        let scope = Scope::Variable {
            namespace: "app".to_owned(),
            name: "PORT".to_owned(),
        };
        let rotation = sandbox.registry.rotate_values(id(), Vec::new(), scope);
        assert_eq!(rotation.await.unwrap().unwrap().removed.len(), 1);
        assert_eq!(sandbox.read().await, [recorded.resource]);
    }

    #[tokio::test]
    async fn a_variant_and_a_resource_can_have_the_same_name() {
        for secret in [false, true] {
            let mut sandbox = Sandbox::new().await;
            let generator = Generator::Text {
                length: TextLength::default(),
                secret,
            };
            let default = SetName::default_of("app");
            let test = SetName {
                variant: Some("test"),
                ..default
            };
            let variables = [default, test].map(|set| WantedValue {
                variable: set.variable("KEY"),
                generator,
            });
            let of_variables = async |sandbox: &Sandbox| {
                let id = sandbox.environment.clone();
                let made = sandbox
                    .registry
                    .make_values(id, variables.to_vec(), InUse::Keep, None);
                let made = made.await.unwrap().unwrap().values;
                <[_; 2]>::try_from(made).unwrap().map(|made| made.value)
            };

            let made = of_variables(&sandbox).await;
            let resource = record("app.test", "a");
            let recorded = sandbox
                .record(resource, vec![wanted("KEY", generator)], Vec::new())
                .await;
            let of_resource = recorded.resource.values[0].text.clone();
            let of_resource = of_resource.map(|text| text.as_str().to_owned());
            assert!(made[0] != made[1] && !made.contains(&of_resource));

            sandbox.reopen().await;
            assert_eq!(of_variables(&sandbox).await, made);
            assert_eq!(sandbox.read().await, [recorded.resource]);

            // Nobody can pass off the secret of one as that of the other.
            if secret {
                let copied = sandbox.registry.change(|transaction| {
                    transaction.execute(
                        "UPDATE generated_value SET sealed =
                             (SELECT sealed FROM generated_value WHERE variant = 'test')
                         WHERE resource = 'test'",
                        [],
                    )
                });
                assert_eq!(copied.await.unwrap(), 1);
                assert_eq!(shown(&sandbox.read().await[0].values), ["KEY=unreadable"]);
            }
        }
    }

    #[tokio::test]
    async fn an_environment_that_is_gone_gets_no_resource() {
        let sandbox = Sandbox::new().await;
        let dev = record("api.dev", "a");
        sandbox.record(dev.clone(), Vec::new(), Vec::new()).await;
        let id = || sandbox.environment.clone();
        let removed = sandbox.registry.remove_environment(id(), vec![dev.clone()]);
        assert!(removed.await.unwrap().is_some());

        assert!(!sandbox.finish("api.dev").await);
        let failed = sandbox
            .registry
            .record_resource(id(), dev, Vec::new(), Vec::new());
        assert!(matches!(failed.await, Err(ChangeError::NoEnvironment)));
        assert_eq!(sandbox.rows("resource").await, 0);
    }

    #[tokio::test]
    async fn nothing_stays_of_a_resource_that_is_forgotten() {
        let sandbox = Sandbox::new().await;
        for resource in ["api.dev", "web.dev"] {
            let secrets = vec![secret("admin", "one")];
            sandbox
                .record(record(resource, "a"), vec![password()], secrets)
                .await;
        }
        // No code can delete a resource and pass over what belongs to it.
        let passed_over = sandbox
            .registry
            .change(|transaction| transaction.execute("DELETE FROM resource", []));
        assert!(passed_over.await.is_err());

        for _ in 0..2 {
            sandbox.forget("api.dev").await;
            for table in ["resource", "generated_value", "resource_secret"] {
                assert_eq!(sandbox.rows(table).await, 1, "{table}");
            }
            assert_eq!(sandbox.list().await[0].record.name, name("web.dev"));
        }
    }

    #[tokio::test]
    async fn the_secrets_of_a_resource_are_encrypted_and_not_listed() {
        let mut sandbox = Sandbox::new().await;
        let supplied = "supplied-by-the-shell";
        let recorded = sandbox
            .record(
                record("api.dev", "a"),
                vec![password(), wanted("port", PORT)],
                vec![secret("admin", supplied)],
            )
            .await;
        let made = shown(&recorded.resource.values);
        let password_text = made[0].strip_prefix("password=").unwrap();
        for text in [password_text, supplied] {
            assert!(!sandbox.is_in_database(text));
            let listed = serde_json::to_string(&sandbox.list().await).unwrap();
            assert!(!listed.contains(text));
        }
        assert_eq!(sandbox.read().await, [recorded.resource]);

        fs::remove_file(sandbox.dir.path().join("vault.key")).unwrap();
        sandbox.reopen().await;
        let [read] = sandbox.read().await.try_into().unwrap();
        assert_eq!(read.record, record("api.dev", "a"));
        // They come sorted by name, and the port is no secret.
        assert_eq!(
            shown(&read.values),
            ["password=unreadable", made[1].as_str()]
        );
        assert_eq!(shown(&read.secrets), ["admin=unreadable"]);

        let again = sandbox
            .record(read.record, vec![password()], Vec::new())
            .await;
        assert_eq!(again.lost, 1);
        assert_ne!(shown(&again.resource.values), made[..1]);
    }

    #[tokio::test]
    async fn a_secret_that_was_copied_to_another_resource_cannot_be_read() {
        let sandbox = Sandbox::new().await;
        for (resource, text) in [("api.dev", "one"), ("web.dev", "two")] {
            let secrets = vec![secret("admin", text)];
            sandbox
                .record(record(resource, "a"), Vec::new(), secrets)
                .await;
        }
        let copied = sandbox.registry.change(|transaction| {
            transaction.execute(
                "UPDATE resource_secret SET sealed =
                     (SELECT sealed FROM resource_secret WHERE namespace = 'api')",
                [],
            )
        });
        assert_eq!(copied.await.unwrap(), 2);
        let read = sandbox.read().await;
        let read = read.iter().map(|resource| shown(&resource.secrets));
        let read: Vec<_> = read.flatten().collect();
        assert_eq!(read, ["admin=one", "admin=unreadable"]);
    }

    #[tokio::test]
    async fn an_environment_goes_only_when_all_of_its_resources_are_named() {
        let sandbox = Sandbox::new().await;
        let record_one = async |resource: &str| {
            let secrets = vec![secret("admin", "one")];
            let recorded = sandbox.record(record(resource, "a"), vec![password()], secrets);
            recorded.await;
        };
        let remove = async |named: &[&str]| {
            let named = named.iter().map(|resource| record(resource, "a")).collect();
            let id = sandbox.environment.clone();
            sandbox.registry.remove_environment(id, named).await
        };
        record_one("api.dev").await;
        sandbox.port_of_variable().await.unwrap();
        let known = ["api.dev"];
        record_one("web.dev").await;
        let before = sandbox.read().await;

        let failed = remove(&known).await;
        assert!(
            matches!(failed, Err(ChangeError::HasResources)),
            "{failed:?}"
        );
        assert_eq!(sandbox.read().await, before);
        assert_eq!(sandbox.rows("generated_value").await, 3);

        // The caller knows an earlier `web.dev`, and not where this one is.
        let earlier = vec![record("api.dev", "a"), record("web.dev", "b")];
        let id = sandbox.environment.clone();
        let failed = sandbox.registry.remove_environment(id, earlier).await;
        assert!(
            matches!(failed, Err(ChangeError::HasResources)),
            "{failed:?}"
        );

        // One that was forgotten in between can be named too.
        let removed = remove(&["api.dev", "web.dev", "web.gone"]).await;
        assert!(removed.unwrap().is_some());
        for table in [
            "environment",
            "resource",
            "generated_value",
            "resource_secret",
        ] {
            assert_eq!(sandbox.rows(table).await, 0, "{table}");
        }
    }
}
