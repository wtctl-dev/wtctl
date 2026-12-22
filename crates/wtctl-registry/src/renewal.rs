//! Replaces generated values, and marks the resources that have to get the new ones. Both
//! are one change, so that no resource has an old value without anybody knowing it.

use std::sync::Arc;

use wtctl_model::{GeneratedValue, InUse, Rotation, Scope, WantedValue};

use crate::generated_value::{Changed, MadeValues, Values};
use crate::resource::Resources;
use crate::{ChangeError, Registry, environment};

impl Registry {
    /// Makes the values that the environment does not have, replaces those that
    /// another generator has made, and returns all that are wanted. There is
    /// nothing to return when there is no such environment. `in_use` says what to do
    /// with a value that a resource uses.
    ///
    /// It counts as a use of the environment. `path` is the root of the worktree,
    /// when the command is `attach`.
    pub async fn make_values(
        &self,
        environment: String,
        wanted: Vec<WantedValue>,
        in_use: InUse,
        path: Option<String>,
    ) -> Result<Option<MadeValues<GeneratedValue>>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            if !environment::record_use(transaction, &environment, path.as_deref())? {
                return Ok(None);
            }
            let resources = Resources::new(transaction, &vault, &environment);
            let used = resources.used_variables()?;
            let values = Values::new(transaction, &vault, &environment);
            let made = values.make_for_variables(wanted, &used, in_use)?;
            resources.mark(&made.owners)?;
            Ok::<_, ChangeError>(Some(made.outcome))
        })
        .await
    }

    /// Destroys the values that the environment has, and makes new ones for those
    /// that are wanted and for those of resources. It does not touch what is outside
    /// the scope, and removes no value that a resource uses.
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
            if !environment::record_use(transaction, &environment, None)? {
                return Ok(None);
            }
            let resources = Resources::new(transaction, &vault, &environment);
            let used = resources.used_variables()?;
            let values = Values::new(transaction, &vault, &environment);
            let Changed { outcome, owners } = values.rotate(wanted, &scope, &used)?;
            Ok::<_, ChangeError>(Some(Rotation {
                renewed: resources.mark(&owners)?,
                ..outcome
            }))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use wtctl_model::{
        Generator, ResourceName, ResourceRecord, ResourceState, SetName, SettingsHash, TextLength,
        Uses, VariableName, WantedResourceValue,
    };

    use super::*;
    use crate::testing::open;

    struct Sandbox {
        dir: tempfile::TempDir,
        registry: Registry,
        environment: String,
    }

    /// Parses a name such as `api.dev`.
    fn split(text: &str) -> (String, String) {
        let (namespace, name) = text.split_once('.').unwrap();
        (namespace.to_owned(), name.to_owned())
    }

    fn resource(text: &str) -> ResourceName {
        let (namespace, name) = split(text);
        ResourceName { namespace, name }
    }

    fn variable(text: &str) -> VariableName {
        let (namespace, name) = split(text);
        SetName::default_of(&namespace).variable(&name)
    }

    fn secret(length: &str) -> Generator {
        Generator::Text {
            length: TextLength::parse(length).unwrap(),
            secret: true,
        }
    }

    fn key_of(namespace: &str) -> Scope {
        Scope::Variable {
            namespace: namespace.to_owned(),
            name: "KEY".to_owned(),
        }
    }

    /// Secret texts of 32 characters for these variables.
    fn wanted(variables: &[&str]) -> Vec<WantedValue> {
        let wanted = variables.iter().map(|name| WantedValue {
            variable: variable(name),
            generator: secret("32"),
        });
        wanted.collect()
    }

    impl Sandbox {
        /// The variables `app.KEY`, `app.FREE` and `web.KEY` have a value, and each resource
        /// has a password.
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let registry = open(dir.path()).await;
            let environment = registry.create_environment("app", "1", "/w").await;
            let sandbox = Self {
                dir,
                registry,
                environment: environment.unwrap(),
            };
            let all = wanted(&["app.KEY", "app.FREE", "web.KEY"]);
            sandbox.make(all, InUse::Replace).await;
            for (name, resources, variables) in [
                ("api.pg", [].as_slice(), [].as_slice()),
                ("web.dev", &["api.pg"], &[]),
                ("web.app", &["web.dev"], &[]),
                ("job.key", &[], &["app.KEY"]),
                ("job.new", &[], &["app.KEY"]),
            ] {
                sandbox.record(name, resources, variables).await;
                if name != "job.new" {
                    let finished = sandbox
                        .registry
                        .finish_resource(sandbox.environment.clone(), resource(name));
                    assert!(finished.await.unwrap());
                }
            }
            sandbox
        }

        async fn record(&self, name: &str, resources: &[&str], variables: &[&str]) {
            let record = ResourceRecord {
                name: resource(name),
                kind: "fake".to_owned(),
                details: serde_json::Value::Null,
                uses: Uses {
                    resources: resources.iter().map(|name| resource(name)).collect(),
                    variables: variables.iter().map(|name| variable(name)).collect(),
                },
                settings: SettingsHash {
                    form: 1,
                    hash: String::new(),
                },
            };
            let password = WantedResourceValue {
                name: "password".to_owned(),
                generator: secret("32"),
            };
            let id = self.environment.clone();
            let recorded = self
                .registry
                .record_resource(id, record, vec![password], Vec::new());
            recorded.await.unwrap();
        }

        /// The values that come of it, in the order in which they are wanted.
        async fn make(&self, wanted: Vec<WantedValue>, in_use: InUse) -> Vec<Option<String>> {
            let id = self.environment.clone();
            let made = self.registry.make_values(id, wanted, in_use, None);
            let made = made.await.unwrap().unwrap().values.into_iter();
            made.map(|made| made.value).collect()
        }

        async fn rotate(&self, wanted: Vec<WantedValue>, scope: Scope) -> Rotation {
            let id = self.environment.clone();
            let rotated = self.registry.rotate_values(id, wanted, scope);
            rotated.await.unwrap().unwrap()
        }

        /// Starts the server again without its key, as far as the registry can tell.
        async fn lose_key(&mut self) {
            fs::remove_file(self.dir.path().join("vault.key")).unwrap();
            self.registry = open(self.dir.path()).await;
        }

        /// Each resource with its password.
        async fn passwords(&self) -> Vec<(String, Option<String>)> {
            let read = self.registry.read_resources(self.environment.clone());
            let read = read.await.unwrap().into_iter().map(|resource| {
                let [password] = resource.values.try_into().unwrap();
                let text = password.text.map(|text| text.as_str().to_owned());
                (resource.record.name.to_string(), text)
            });
            read.collect()
        }

        /// The resources that are to be renewed.
        async fn renewing(&self) -> Vec<String> {
            let listed = self.registry.resources(self.environment.clone());
            let listed = listed.await.unwrap().into_iter();
            let renewing = listed.filter(|listed| listed.state == ResourceState::Renewing);
            names(renewing.map(|listed| listed.record.name))
        }
    }

    fn names(names: impl IntoIterator<Item = impl ToString>) -> Vec<String> {
        names.into_iter().map(|name| name.to_string()).collect()
    }

    /// The names of those that differ.
    fn changed(
        before: &[(String, Option<String>)],
        after: &[(String, Option<String>)],
    ) -> Vec<String> {
        let pairs = before.iter().zip(after);
        let changed = pairs.filter(|(before, after)| before != after);
        changed.map(|(before, _)| before.0.clone()).collect()
    }

    #[tokio::test]
    async fn every_resource_that_needs_a_replaced_value_is_marked() {
        for (scope, rotated, passwords, renewed) in [
            (
                // The value of a resource, which others use through one link and two.
                Scope::Namespace("api".to_owned()),
                [].as_slice(),
                ["api.pg"].as_slice(),
                ["api.pg", "web.app", "web.dev"].as_slice(),
            ),
            (
                // `job.new` is still to be created, and gets the new value then.
                key_of("app"),
                &["app.KEY"],
                &[],
                &["job.key"],
            ),
            (key_of("web"), &["web.KEY"], &[], &[]),
            (
                Scope::Environment,
                &["app.KEY", "web.KEY"],
                &["api.pg", "job.key", "job.new", "web.app", "web.dev"],
                &["api.pg", "job.key", "web.app", "web.dev"],
            ),
        ] {
            let sandbox = Sandbox::new().await;
            let before = sandbox.passwords().await;
            let wanted = wanted(&["app.KEY", "web.KEY"]);
            let rotation = sandbox.rotate(wanted, scope.clone()).await;
            assert_eq!(names(rotation.rotated), rotated, "{scope:?}");
            assert_eq!(names(rotation.renewed), renewed, "{scope:?}");
            assert_eq!(sandbox.renewing().await, renewed, "{scope:?}");
            let after = sandbox.passwords().await;
            assert_eq!(changed(&before, &after), passwords, "{scope:?}");
        }
    }

    #[tokio::test]
    async fn a_resource_stays_marked_until_it_is_reported_ready() {
        let sandbox = Sandbox::new().await;
        let api = Scope::Namespace("api".to_owned());
        let first = sandbox.rotate(Vec::new(), api.clone()).await;
        // Nobody renews it, and it is rotated once more.
        let second = sandbox.rotate(Vec::new(), api).await;
        assert_eq!(second.renewed, first.renewed);

        let id = sandbox.environment.clone();
        let finished = sandbox.registry.finish_resource(id, resource("api.pg"));
        assert!(finished.await.unwrap());
        assert_eq!(sandbox.renewing().await, ["web.app", "web.dev"]);
    }

    #[tokio::test]
    async fn a_value_that_a_resource_uses_is_not_removed() {
        for scope in [
            Scope::Environment,
            Scope::Namespace("app".to_owned()),
            key_of("app"),
        ] {
            let sandbox = Sandbox::new().await;
            let key = sandbox.make(wanted(&["app.KEY"]), InUse::Keep).await;
            // The config asks for neither `app.KEY` nor `app.FREE` any more.
            let rotation = sandbox.rotate(wanted(&["web.KEY"]), scope.clone()).await;
            let removed = names(rotation.removed);
            assert!(!removed.contains(&"app.KEY".to_owned()), "{scope:?}");
            let is_free_removed = !matches!(scope, Scope::Variable { .. });
            assert_eq!(removed.contains(&"app.FREE".to_owned()), is_free_removed);
            let after = sandbox.make(wanted(&["app.KEY"]), InUse::Keep).await;
            assert_eq!(after, key, "{scope:?}");
        }
    }

    #[tokio::test]
    async fn a_changed_generator_replaces_a_value_in_use_only_when_that_is_asked_for() {
        let sandbox = Sandbox::new().await;
        let mut wanted = wanted(&["app.KEY", "app.FREE"]);
        let before = sandbox.make(wanted.clone(), InUse::Keep).await;
        for wanted in &mut wanted {
            wanted.generator = secret("64");
        }
        let length = |value: &Option<String>| value.as_ref().unwrap().len();

        let kept = sandbox.make(wanted.clone(), InUse::Keep).await;
        assert_eq!(kept[0], before[0]);
        assert_eq!(length(&kept[1]), 64);
        assert_eq!(sandbox.renewing().await, [""; 0]);

        let replaced = sandbox.make(wanted, InUse::Replace).await;
        assert_eq!(length(&replaced[0]), 64);
        assert_eq!(replaced[1], kept[1]);
        assert_eq!(sandbox.renewing().await, ["job.key"]);
    }

    #[tokio::test]
    async fn a_lost_value_in_use_is_made_again_only_when_that_is_asked_for() {
        let mut sandbox = Sandbox::new().await;
        sandbox.lose_key().await;
        let wanted = wanted(&["app.KEY", "app.FREE"]);

        let kept = sandbox.make(wanted.clone(), InUse::Keep).await;
        assert_eq!(kept[0], None);
        assert!(kept[1].is_some());
        assert_eq!(sandbox.renewing().await, [""; 0]);
        let passwords = sandbox.passwords().await;
        assert!(passwords.iter().all(|(_, password)| password.is_none()));

        let replaced = sandbox.make(wanted, InUse::Replace).await;
        assert!(replaced[0].is_some());
        assert_eq!(replaced[1], kept[1]);
        // The password of each was lost too.
        let passwords = sandbox.passwords().await;
        assert!(passwords.iter().all(|(_, password)| password.is_some()));
        let all_but_the_new_one = ["api.pg", "job.key", "web.app", "web.dev"];
        assert_eq!(sandbox.renewing().await, all_but_the_new_one);
    }
}
