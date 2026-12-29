//! Replaces generated values, and gives the new ones to the resources that need them.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;

use wtctl_config::{Config, Node, Value};
use wtctl_model::{
    GeneratedValue, Id, ResourceName, ResourceRecord, ResourceState, Rotation, Scope,
    StoredResource, StoredVaultValue, ValueOwner, VaultName, WantedValue, affected_by,
};

use super::resources::{
    Declared, Folders, Leftover, NotSetUp, Resources, Resumed, SuspensionRecords,
};
use super::settings::{SettingsError, declared, missing_for_resources};
use super::variables::{Missing, Sources, wanted_values};
use super::vault::needed_from_vault_by_resources;

/// What the server keeps of the values of one environment, next to its resources.
pub(crate) trait ValueRecords: SuspensionRecords {
    /// The values of these variables. One that a resource uses is not replaced.
    async fn values(&self, wanted: Vec<WantedValue>) -> Result<Vec<GeneratedValue>, Self::Error>;

    /// Replaces the values in the scope, and calls the resources unfinished that need a new
    /// one.
    async fn rotate(
        &self,
        wanted: Vec<WantedValue>,
        scope: &Scope,
    ) -> Result<Rotation, Self::Error>;

    /// What the vault has of these values, which apply in the environment. `project` is the
    /// one that it belongs to.
    async fn vault_values(
        &self,
        project: &Id,
        names: Vec<VaultName>,
    ) -> Result<Vec<StoredVaultValue>, Self::Error>;
}

/// What a person should know after values were replaced, or after that failed. Nothing else knows
/// of it any more.
#[derive(Debug, Default)]
pub(crate) struct RotationReport {
    /// There is something when the environment was suspended.
    pub(crate) resumed: Option<Resumed>,
    /// What stays of a resource whose environment is gone.
    pub(crate) leftovers: Vec<Leftover>,
}

/// Why values were not replaced, or did not get to every resource.
#[derive(Debug)]
pub(crate) enum NotRotated<E> {
    /// Renewing a resource needs these, and there is at least one. Nothing was replaced.
    ValueMissing(Vec<Missing>),
    /// The resource cannot be renewed before `attach` was run. Nothing was replaced.
    AttachFirst {
        resource: ResourceName,
        reason: Unfit,
    },
    Settings(SettingsError),
    Resources(NotSetUp<E>),
}

/// Why a resource cannot be renewed as it is.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Unfit {
    #[error("it is not what the config asks for any more")]
    ConfigChanged,
    #[error("it uses the resource {0}, which is unfinished")]
    UsesUnfinished(ResourceName),
}

impl<E> From<NotSetUp<E>> for NotRotated<E> {
    fn from(error: NotSetUp<E>) -> Self {
        Self::Resources(error)
    }
}

impl<R: ValueRecords> Resources<R> {
    /// Replaces the generated values in the scope, and renews each resource that needs a new
    /// one. `environment` is the ID of the environment, and `worktree` the folder that it is
    /// for. When the environment is suspended, all of it is started first. What a person should
    /// know is added to `report`, also when this fails.
    pub(crate) async fn rotate(
        &self,
        mut config: Config,
        scope: &Scope,
        environment: &str,
        worktree: &Path,
        shell: impl Fn(&str) -> Option<OsString>,
        report: &mut RotationReport,
    ) -> Result<Rotation, NotRotated<R::Error>> {
        let wanted = wanted_values(&config);
        let folders = Folders::new(worktree, &config);
        let _lock = self.records.lock().await.map_err(NotSetUp::Records)?;
        // Renewing starts a resource, and would leave the others stopped.
        report.resumed = self.resume_locked(&folders).await?;
        let recorded = self.records.read().await.map_err(NotSetUp::Records)?;
        let replaced = replaced(&recorded, &wanted, scope);
        let affected = affected(&recorded, &replaced);
        // It does not matter what any other resource needs.
        config.retain_resources(&affected);
        let used = wanted_by_resources(&config);

        let mut sources = Sources {
            environment,
            generated: self.values_of(&used).await?,
            vault: self.vault_values_for(&config).await?,
            outputs: BTreeMap::new(),
            shell,
        };
        let missing = missing(&config, &sources, &replaced);
        if !missing.is_empty() {
            return Err(NotRotated::ValueMissing(missing));
        }
        // All that are still lost are replaced, and until then any text will do.
        for made in &mut sources.generated {
            made.value.get_or_insert_default();
        }
        let current = declared(&config, &self.adapters, &sources).map_err(NotRotated::Settings)?;
        let refilled = with_the_same_settings(&recorded, &current);
        let unfit = unfit(&recorded, &affected, &refilled, &replaced, &folders);
        if let Some((resource, reason)) = unfit {
            return Err(NotRotated::AttachFirst { resource, reason });
        }
        let unreadable = unreadable(&recorded, &affected, &refilled, &replaced);
        if !unreadable.is_empty() {
            return Err(NotRotated::ValueMissing(unreadable));
        }

        let rotated = self.records.rotate(wanted, scope).await;
        let rotation = rotated.map_err(NotSetUp::Records)?;
        // From here on, there is no way back, because the old values are gone.
        if !rotation.renewed.is_empty() {
            config.retain_resources(&refilled);
            sources.generated = self.values_of(&used).await?;
            let declared = declared(&config, &self.adapters, &sources);
            let declared = declared.map_err(NotRotated::Settings)?;
            let renewed = self.renew(declared, &rotation.renewed, &folders, &mut report.leftovers);
            renewed.await?;
        }
        Ok(rotation)
    }

    async fn values_of(
        &self,
        wanted: &[WantedValue],
    ) -> Result<Vec<GeneratedValue>, NotSetUp<R::Error>> {
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let values = self.records.values(wanted.to_vec()).await;
        values.map_err(NotSetUp::Records)
    }

    async fn vault_values_for(
        &self,
        config: &Config,
    ) -> Result<Vec<StoredVaultValue>, NotSetUp<R::Error>> {
        let needed = needed_from_vault_by_resources(config);
        if needed.is_empty() {
            return Ok(Vec::new());
        }
        let values = self.records.vault_values(&config.project, needed).await;
        values.map_err(NotSetUp::Records)
    }
}

/// Whose values will be replaced.
fn replaced(
    recorded: &[StoredResource],
    wanted: &[WantedValue],
    scope: &Scope,
) -> BTreeSet<ValueOwner> {
    let variables = wanted.iter();
    let variables = variables.map(|wanted| ValueOwner::Variable(wanted.variable.clone()));
    let owners = variables.chain(recorded.iter().flat_map(own_values));
    owners.filter(|owner| scope.holds(owner)).collect()
}

/// The resources that will have to be renewed then.
fn affected(
    recorded: &[StoredResource],
    replaced: &BTreeSet<ValueOwner>,
) -> BTreeSet<ResourceName> {
    let mut affected = affected_by(replaced, &recorded.iter().map(|stored| &stored.record));
    for stored in recorded {
        match stored.state {
            ResourceState::Ready | ResourceState::Renewing => {}
            // It gets the new values when it is created.
            ResourceState::Creating => {
                affected.remove(&stored.record.name);
            }
        }
    }
    affected
}

/// The resources that are what the config asks for. Their secrets can be filled in from it.
fn with_the_same_settings(
    recorded: &[StoredResource],
    declared: &[Declared],
) -> BTreeSet<ResourceName> {
    let same = declared.iter().filter(|declared| {
        let settings = declared.settings_hash();
        let mut recorded = recorded.iter().map(|stored| &stored.record);
        recorded.any(|r| r.name == declared.name && !settings.is_change_from(&r.settings))
    });
    same.map(|declared| declared.name.clone()).collect()
}

/// One of the `affected` resources that cannot be given its new values, if there is any.
fn unfit(
    recorded: &[StoredResource],
    affected: &BTreeSet<ResourceName>,
    refilled: &BTreeSet<ResourceName>,
    replaced: &BTreeSet<ValueOwner>,
    folders: &Folders,
) -> Option<(ResourceName, Unfit)> {
    // Nobody can tell what these will give.
    let unfinished: BTreeSet<_> = recorded
        .iter()
        .filter(|stored| stored.state != ResourceState::Ready)
        .map(|stored| &stored.record.name)
        .filter(|name| !affected.contains(name))
        .collect();
    let mut of_affected = recorded
        .iter()
        .filter(|stored| affected.contains(&stored.record.name));
    of_affected.find_map(|stored| {
        let ResourceRecord { name, uses, .. } = &stored.record;
        if let Some(used) = uses.resources.iter().find(|r| unfinished.contains(r)) {
            return Some((name.clone(), Unfit::UsesUnfinished(used.clone())));
        }
        // Without the config, its secrets stay as they are, and have to be right.
        let mut variables = uses.variables.iter().cloned().map(ValueOwner::Variable);
        let has_right_secrets = stored.state == ResourceState::Ready
            && !variables.any(|owner| replaced.contains(&owner))
            && !uses.resources.iter().any(|r| affected.contains(r));
        // When its namespace is gone too, nobody can tell where its files are.
        let is_fit = refilled.contains(name) || (has_right_secrets && folders.of(name).is_ok());
        (!is_fit).then(|| (name.clone(), Unfit::ConfigChanged))
    })
}

fn own_values(stored: &StoredResource) -> impl Iterator<Item = ValueOwner> {
    let values = stored.values.iter();
    values.map(|value| owner(stored, &value.name))
}

fn owner(stored: &StoredResource, value: &str) -> ValueOwner {
    ValueOwner::Resource {
        resource: stored.record.name.clone(),
        value: value.to_owned(),
    }
}

/// The generated values of variables that the resources of the config need.
fn wanted_by_resources(config: &Config) -> Vec<WantedValue> {
    let needed = config.needed_by_resources().into_iter();
    let wanted = needed.filter_map(|node| match node {
        Node::Variable(variable, Value::Generated(generator)) => Some(WantedValue {
            variable: variable.clone(),
            generator: *generator,
        }),
        Node::Variable(_, Value::Text(_)) | Node::Resource(..) => None,
    });
    wanted.collect()
}

/// What the resources of the config refer to and nobody gives, apart from what is
/// replaced.
fn missing(
    config: &Config,
    sources: &Sources<'_, impl Fn(&str) -> Option<OsString>>,
    replaced: &BTreeSet<ValueOwner>,
) -> Vec<Missing> {
    let needed = needed_from_vault_by_resources(config);
    let gaps = needed
        .iter()
        .filter_map(|name| sources.in_vault(name).err());
    let gaps: Vec<_> = gaps.collect();
    let mut missing = missing_for_resources(config, &gaps, &sources.shell);
    let lost = sources.generated.iter().filter(|made| made.value.is_none());
    let lost = lost.map(|made| ValueOwner::Variable(made.variable.clone()));
    missing.extend(
        lost.filter(|owner| !replaced.contains(owner))
            .map(Missing::Unreadable),
    );
    missing
}

/// What is stored of the `affected` resources and of those that they use, and cannot be
/// decrypted, apart from what is replaced or `refilled` from the config.
fn unreadable(
    recorded: &[StoredResource],
    affected: &BTreeSet<ResourceName>,
    refilled: &BTreeSet<ResourceName>,
    replaced: &BTreeSet<ValueOwner>,
) -> Vec<Missing> {
    let of_affected = recorded
        .iter()
        .filter(|stored| affected.contains(&stored.record.name));
    let used: BTreeSet<_> = of_affected
        .flat_map(|stored| &stored.record.uses.resources)
        .collect();
    let mut unreadable = Vec::new();
    for stored in recorded {
        let name = &stored.record.name;
        if !affected.contains(name) && !used.contains(name) {
            continue;
        }
        let own = stored.values.iter().filter(|value| value.text.is_none());
        let own = own.map(|value| owner(stored, &value.name));
        unreadable.extend(own.filter(|owner| !replaced.contains(owner)));
        if !refilled.contains(name) {
            let secrets = stored.secrets.iter().filter(|value| value.text.is_none());
            unreadable.extend(secrets.map(|value| owner(stored, &value.name)));
        }
    }
    unreadable.into_iter().map(Missing::Unreadable).collect()
}

#[cfg(test)]
mod tests {
    use super::super::resources::testing::{FakeStep, World, actions, name};
    use super::*;

    const ALL: Scope = Scope::Environment;

    /// `app.web` uses an output of `app.dev`, and `app.job` the variable `KEY`.
    const CONFIG: &str = "\
project: w8n3r6ty
namespace: app
variables:
  KEY: {generate: text, secret: true}
resources:
  dev: {kind: fake, server: {password: '${vault.ADMIN}'}}
  job: {kind: fake, server: {password: 'key ${KEY}'}}
  web: {kind: fake, server: {password: 'pw ${resource.dev.URL}'}}
";

    const FILES: [&str; 3] = ["local/app_dev", "local/app_job", "local/app_web"];

    /// `CONFIG` without the lines that hold any of these parts.
    fn without(parts: &[&str]) -> String {
        let lines = CONFIG.lines();
        let kept = lines.filter(|line| !parts.iter().any(|part| line.contains(part)));
        kept.collect::<Vec<_>>().join("\n")
    }

    fn key() -> Scope {
        Scope::Variable {
            namespace: "app".to_owned(),
            name: "KEY".to_owned(),
        }
    }

    /// The environment has what `CONFIG` asks for, and each resource has data.
    async fn attached() -> World {
        let world = World::new().await;
        world.set_vault_value("ADMIN", Some("first")).await;
        world.attach(CONFIG).await.unwrap();
        for file in FILES {
            world.add_data(file, "of the app");
        }
        world.take_log();
        world
    }

    /// The lines of the files that differ, such as `app_dev token`.
    fn changed(before: &[String; 3], after: &[String; 3]) -> Vec<String> {
        let mut changed = Vec::new();
        for (file, (before, after)) in FILES.iter().zip(before.iter().zip(after)) {
            assert!(after.ends_with("\ndata of the app"), "{after}");
            assert_eq!(before.lines().count(), after.lines().count());
            let lines = before.lines().zip(after.lines());
            let lines = lines.filter(|(before, after)| before != after);
            changed.extend(lines.map(|(line, _)| {
                let what = line.split(' ').next().unwrap();
                format!("{} {what}", file.replace("local/", ""))
            }));
        }
        changed
    }

    /// The parts of what the server and the resources have that have to agree.
    async fn assert_agreement(world: &World) {
        for stored in world.stored().await {
            let file = format!("local/{}", stored.record.name.to_string().replace('.', "_"));
            let content = world.content(&file);
            for value in stored.values.iter().chain(&stored.secrets) {
                let text = value.text.as_ref().unwrap().as_str();
                assert!(content.contains(text), "{file}: {}", value.name);
            }
        }
        // `web` has the address that `dev` has by now.
        let outputs = world.resources.outputs().await.unwrap();
        let url = outputs[&name("app.dev")].as_ref().unwrap()[&"URL".into()].as_str();
        assert!(world.content("local/app_web").contains(url));
    }

    #[tokio::test]
    async fn a_suspended_environment_runs_before_a_value_is_replaced() {
        let world = attached().await;
        let running = FILES.map(|file| world.content(file));
        world.resources.suspend().await.unwrap();
        let stopped = FILES.map(|file| world.content(file));
        world.take_log();

        world.fail(FakeStep::Resume, "app_dev");
        assert!(world.rotate(CONFIG, key()).await.is_err());
        assert_eq!(FILES.map(|file| world.content(file)), stopped);

        world.take_log();
        world.rotate(CONFIG, key()).await.unwrap();
        let log = [
            "resume app_dev",
            "resume app_job",
            "resume app_web",
            "renew app_job",
        ];
        assert_eq!(world.take_log(), log);
        let after = FILES.map(|file| world.content(file));
        assert_eq!(changed(&running, &after), ["app_job password"]);
    }

    #[tokio::test]
    async fn every_resource_that_needs_a_new_value_gets_it_in_order_and_keeps_its_data() {
        for (scope, log, lines) in [
            (
                ALL,
                ["renew app_dev", "renew app_job", "renew app_web"].as_slice(),
                [
                    "app_dev token",
                    "app_job token",
                    "app_job password",
                    "app_web token",
                    "app_web password",
                ]
                .as_slice(),
            ),
            (key(), &["renew app_job"], &["app_job password"]),
        ] {
            let world = attached().await;
            let before = FILES.map(|file| world.content(file));
            let rotation = world.rotate(CONFIG, scope).await.unwrap();
            assert_eq!(world.take_log(), log);
            assert_eq!(rotation.renewed.len(), log.len());
            assert_eq!(rotation.rotated.len(), 1);
            let after = FILES.map(|file| world.content(file));
            assert_eq!(changed(&before, &after), lines);
            assert_agreement(&world).await;
            let ready = ["app.dev ready", "app.job ready", "app.web ready"];
            assert_eq!(world.recorded().await, ready);
        }
    }

    #[tokio::test]
    async fn the_next_attach_finishes_a_renewal_that_failed() {
        let world = attached().await;
        let before = FILES.map(|file| world.content(file));
        world.fail(FakeStep::Renew, "app_job");
        let failed = world.rotate(CONFIG, ALL).await.unwrap_err();
        assert!(
            matches!(&failed, NotRotated::Resources(NotSetUp::NotRenewed { resource, .. })
                if *resource == name("app.job")),
            "{failed:?}"
        );
        let expected = ["app.dev ready", "app.job renewing", "app.web renewing"];
        assert_eq!(world.recorded().await, expected);
        world.take_log();

        let report = world.attach(CONFIG).await.unwrap();
        let expected = ["app.dev kept", "app.job renewed", "app.web renewed"];
        assert_eq!(actions(&report), expected);
        assert_eq!(world.take_log(), ["renew app_job", "renew app_web"]);
        let after = FILES.map(|file| world.content(file));
        assert_eq!(changed(&before, &after).len(), 5);
        assert_agreement(&world).await;
    }

    #[tokio::test]
    async fn a_missing_value_stops_it_before_anything_is_replaced() {
        let world = attached().await;
        let before = world.stored().await;
        world.set_vault_value("ADMIN", None).await;
        let failed = world.rotate(CONFIG, ALL).await.unwrap_err();
        let NotRotated::ValueMissing(missing) = failed else {
            panic!("{failed:?}");
        };
        let [missing] = missing.try_into().unwrap();
        assert!(missing.to_string().contains("no value ADMIN"), "{missing}");
        assert_eq!(world.stored().await, before);
        assert_eq!(world.take_log(), [""; 0]);

        // `job` does not need it.
        let rotation = world.rotate(CONFIG, key()).await.unwrap();
        assert_eq!(rotation.renewed, [name("app.job")]);
    }

    #[tokio::test]
    async fn a_value_that_is_lost_stops_it_unless_it_is_replaced() {
        let world = attached().await;
        world.lose_key();
        // The token of `job` stays, and nobody can read it.
        let failed = world.rotate(CONFIG, key()).await.unwrap_err();
        let NotRotated::ValueMissing(missing) = failed else {
            panic!("{failed:?}");
        };
        let [missing] = missing.try_into().unwrap();
        let expected = "the value `token` of the resource app.job cannot be decrypted";
        assert!(missing.to_string().starts_with(expected), "{missing}");
        let ready = ["app.dev ready", "app.job ready", "app.web ready"];
        assert_eq!(world.recorded().await, ready);
    }

    #[tokio::test]
    async fn attach_renews_what_uses_a_value_whose_generator_was_changed() {
        let world = attached().await;
        let before = FILES.map(|file| world.content(file));
        let longer = CONFIG.replace("generate: text,", "generate: text, length: 64,");
        let report = world.attach(&longer).await.unwrap();
        let expected = ["app.dev kept", "app.job renewed", "app.web kept"];
        assert_eq!(actions(&report), expected);
        assert_eq!(world.take_log(), ["renew app_job"]);
        let after = FILES.map(|file| world.content(file));
        assert_eq!(changed(&before, &after), ["app_job password"]);
        assert_agreement(&world).await;
    }

    /// The next `attach` removes it, and that has to work until then.
    #[tokio::test]
    async fn a_resource_that_the_config_no_longer_has_gets_what_can_be_told() {
        let world = attached().await;
        let before = FILES.map(|file| world.content(file));
        // `KEY` is kept, because `job` still uses it.
        let rotation = world.rotate(&without(&["job:", "KEY:"]), ALL).await;
        assert_eq!(rotation.unwrap().removed, []);
        let after = FILES.map(|file| world.content(file));
        let password = "app_job password".to_owned();
        assert!(!changed(&before, &after).contains(&password));
        assert_agreement(&world).await;

        // Nobody knows any more how its password was made of `KEY`.
        assert_attach_first(
            &world,
            &without(&["job:"]),
            "app.job",
            &Unfit::ConfigChanged,
        )
        .await;
    }

    #[tokio::test]
    async fn a_resource_is_renewed_with_the_files_of_the_worktree() {
        let world = World::new().await;
        world.set_vault_value("ADMIN", Some("first")).await;
        world.write("seed", "first");
        let config = CONFIG.replace("job: {kind: fake,", "job: {kind: fake, file: seed,");
        world.attach(&config).await.unwrap();
        world.write("seed", "second");
        world.rotate(&config, key()).await.unwrap();
        assert!(world.content("local/app_job").ends_with("\nfile second"));
    }

    /// Without its namespace, nobody can tell where the files of a resource are.
    #[tokio::test]
    async fn a_resource_whose_namespace_is_gone_stops_it_before_anything_is_replaced() {
        let world = attached().await;
        let other = "project: w8n3r6ty\nnamespace: other\n";
        assert_attach_first(&world, other, "app.dev", &Unfit::ConfigChanged).await;
        assert_eq!(world.take_log(), [""; 0]);
    }

    /// Asserts that rotating everything names this resource, and changes nothing.
    async fn assert_attach_first(world: &World, config: &str, resource: &str, why: &Unfit) {
        let before = world.stored().await;
        let failed = world.rotate(config, ALL).await.unwrap_err();
        assert!(
            matches!(&failed, NotRotated::AttachFirst { resource: found, reason }
                if *found == name(resource) && reason == why),
            "{failed:?}"
        );
        assert_eq!(world.stored().await, before);
    }

    #[tokio::test]
    async fn a_resource_with_other_settings_stops_it_before_anything_is_replaced() {
        let world = attached().await;
        let other = CONFIG.replace("job: {kind: fake,", "job: {kind: fake, size: 7,");
        assert_attach_first(&world, &other, "app.job", &Unfit::ConfigChanged).await;
        assert_eq!(world.take_log(), [""; 0]);
    }

    /// Otherwise `web` would be ready with an address that `dev` never gets.
    #[tokio::test]
    async fn an_unfinished_resource_stops_it_when_another_needs_its_output() {
        let world = attached().await;
        let other = CONFIG.replace("dev: {kind: fake,", "dev: {kind: fake, size: 7,");
        world.fail(FakeStep::Create, "app_dev");
        world.attach(&other).await.unwrap_err();
        let expected = ["app.dev unfinished", "app.job ready", "app.web renewing"];
        assert_eq!(world.recorded().await, expected);
        let why = Unfit::UsesUnfinished(name("app.dev"));
        assert_attach_first(&world, &other, "app.web", &why).await;

        let report = world.attach(&other).await.unwrap();
        let expected = ["app.dev finished", "app.job kept", "app.web renewed"];
        assert_eq!(actions(&report), expected);
        assert_agreement(&world).await;
    }

    #[tokio::test]
    async fn a_lost_secret_that_the_config_cannot_give_again_stops_it() {
        let world = World::new().await;
        world.set_vault_value("ADMIN", Some("first")).await;
        world.attach(&without(&["web:"])).await.unwrap();
        world.lose_key();
        let before = world.stored().await;
        let failed = world.rotate(&without(&["web:", "dev:"]), ALL).await;
        let NotRotated::ValueMissing(missing) = failed.unwrap_err() else {
            panic!("another error");
        };
        let [missing] = missing.try_into().unwrap();
        assert!(missing.to_string().contains("app.dev"), "{missing}");
        assert_eq!(world.stored().await, before);
    }
}
