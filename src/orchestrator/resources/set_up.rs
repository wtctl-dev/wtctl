use std::collections::{BTreeMap, BTreeSet};

use wtctl_adapters::{Effect, Failure, Plan};
use wtctl_model::{
    Id, ResourceName, ResourceRecord, ResourceSecret, ResourceState, SettingsHash, StoredResource,
    StoredResourceValue, Uses,
};

use super::given::Given;
use super::order::{Linked, sorted};
use super::{
    Action, Cause, Declared, Details, Folders, Leftover, NotSetUp, Reason, Records, Removed,
    Report, Resources, SuspensionRecords,
};

/// What there is to do, after a look at what there is. No resource was created or removed yet.
/// `L` is the lock of the environment. As long as it is held, nobody else changes what this goes
/// by.
pub(crate) struct Prepared<L> {
    todo: Todo,
    lock: L,
}

struct Todo {
    steps: Vec<Step>,
    stale: Vec<Stale>,
    folders: Folders,
}

impl<L> Prepared<L> {
    /// The resources that the create hooks have not known yet: those that are about to be
    /// created, and those that were created since the hooks last succeeded.
    pub(crate) fn new_resources(&self) -> BTreeSet<ResourceName> {
        let new = self.todo.steps.iter().filter_map(|step| match step {
            Step::Create { declared, .. } => Some(&declared.name),
            Step::Keep { stored, .. } => stored.is_new.then_some(&stored.record.name),
        });
        new.cloned().collect()
    }
}

/// What there is to do for a resource that the config asks for.
enum Step {
    /// One with other settings may have to be removed before.
    Create { declared: Declared, action: Action },
    /// The resource was begun or is ready, with the same settings.
    Keep {
        stored: Box<StoredResource>,
        declared: Declared,
        settings: SettingsHash,
    },
}

/// A resource that is not what the config asks for.
struct Stale {
    stored: StoredResource,
    reason: Reason,
}

impl Linked for Stale {
    fn name(&self) -> &ResourceName {
        self.stored.name()
    }

    fn uses(&self) -> &Uses {
        self.stored.uses()
    }
}

impl Todo {
    /// Whether a resource that is to be created or removed uses one that stays, which then has to
    /// run. A database is an example, whose server is in a container.
    fn needs_what_stays(&self) -> bool {
        let mut kept = BTreeSet::new();
        let mut changing = Vec::new();
        for step in &self.steps {
            match step {
                Step::Create { declared, .. } => changing.push(&declared.uses),
                Step::Keep { stored, .. } => {
                    kept.insert(&stored.record.name);
                }
            }
        }
        changing.extend(self.stale.iter().map(Linked::uses));
        let mut used = changing.iter().flat_map(|uses| &uses.resources);
        used.any(|name| kept.contains(name))
    }
}

impl<R: SuspensionRecords> Resources<R> {
    /// Compares the resources that the config asks for with those of the environment, and
    /// checks all that are to be created. The caller takes the `lock` before it reads any value
    /// that `declared` holds, because another command could replace it.
    ///
    /// When the environment is suspended and that needs a resource which stays, everything is
    /// started again before. If this fails, `not_resumed` says why, and it goes on: another
    /// setting can be the very thing that puts it right.
    pub(crate) async fn prepare(
        &self,
        lock: R::Lock,
        declared: Vec<Declared>,
        folders: Folders,
        not_resumed: &mut Option<NotSetUp<R::Error>>,
    ) -> Result<Prepared<R::Lock>, NotSetUp<R::Error>> {
        let recorded = self.records.read().await.map_err(NotSetUp::Records)?;
        let (steps, stale) = self.compare(declared, recorded);
        let todo = Todo {
            steps,
            stale,
            folders,
        };
        if todo.needs_what_stays() {
            match self.resume_locked(&todo.folders).await {
                // `set_up` finishes those that are unfinished.
                Ok(_) => {}
                Err(error @ NotSetUp::NotStarted { .. }) => *not_resumed = Some(error),
                Err(error) => return Err(error),
            }
        }

        // Each step comes after those whose outputs it can use, and sees them as `set_up`
        // will leave them.
        let mut given = Given::new(&self.adapters);
        for step in &todo.steps {
            match step {
                // One that is recorded is not checked. Its server was chosen when it was
                // begun, and the settings could lead to another one by now.
                Step::Create { declared, .. } => {
                    let not_created = not_created(&declared.name);
                    let values = declared.fill(&given).map_err(&not_created)?.values();
                    let folder = todo.folders.of(&declared.name).map_err(&not_created)?;
                    let (kind, settings) = (&declared.kind, &declared.settings);
                    let checked = self.adapters.check(kind, settings, &values, folder);
                    checked.await.map_err(&not_created)?;
                }
                Step::Keep {
                    stored, declared, ..
                } => {
                    let secrets = declared.secrets_when_kept(stored.state, &given);
                    let secrets = secrets.map_err(not_finished(stored))?;
                    // The address of an unfinished one is known, but nothing may be there
                    // yet, or not with these values. So it counts as one that is still to
                    // come.
                    if stored.state == ResourceState::Ready {
                        let mut stored = StoredResource::clone(stored);
                        put_secrets(&mut stored, secrets);
                        given.add(stored);
                    }
                }
            }
        }
        Ok(Prepared { todo, lock })
    }

    /// Brings the resources of the environment in line with those that the config asks
    /// for, and starts those that have stopped. When it is cut short, the next run goes on from
    /// there. What is done is added to `report`, also when this fails.
    pub(crate) async fn set_up(
        &self,
        project: &Id,
        environment: &Id,
        Prepared { todo, lock: _lock }: Prepared<R::Lock>,
        report: &mut Report,
    ) -> Result<(), NotSetUp<R::Error>> {
        let was_suspended = self.begin_to_resume().await?;
        self.bring_in_line(project, environment, todo, report)
            .await?;
        if was_suspended {
            self.end_suspension().await?;
        }
        Ok(())
    }
}

impl<R> Resources<R> {
    /// Finds out what there is to do, and before that, what there is to remove. Each is in its
    /// order.
    fn compare(
        &self,
        declared: Vec<Declared>,
        recorded: Vec<StoredResource>,
    ) -> (Vec<Step>, Vec<Stale>) {
        let (looked_at, mut stale) = compare_settings(declared, recorded);
        let mut steps = Vec::with_capacity(looked_at.len());
        // A host comes before what is inside of it, so by then it is known whether it goes.
        for step in looked_at {
            let Step::Keep {
                stored,
                declared,
                settings,
            } = step
            else {
                steps.push(step);
                continue;
            };
            let going: Vec<_> = stale.iter().map(|stale| &stale.stored).collect();
            if let Some(host) = self.host_among(&stored, &going) {
                let cause = Cause::HostRemoved(host.clone());
                let action = Action::Rebuilt(cause.clone());
                let reason = Reason::Rebuilt(cause);
                let stored = *stored;
                stale.push(Stale { stored, reason });
                steps.push(Step::Create { declared, action });
            } else {
                steps.push(Step::Keep {
                    stored,
                    declared,
                    settings,
                });
            }
        }
        let mut stale = sorted(stale);
        stale.reverse();
        (steps, stale)
    }
}

impl<R: Records> Resources<R> {
    async fn bring_in_line(
        &self,
        project: &Id,
        environment: &Id,
        Todo {
            steps,
            stale,
            folders,
        }: Todo,
        report: &mut Report,
    ) -> Result<(), NotSetUp<R::Error>> {
        let all_stale: Vec<_> = stale.iter().map(|stale| &stale.stored).collect();
        for Stale { stored, reason } in &stale {
            let (name, kind) = (&stored.record.name, &stored.record.kind);
            let parts = self.remove_among(stored, &all_stale).await;
            report
                .leftovers
                .extend(parts.map_err(NotSetUp::NotRemoved)?);
            report.removed.push(Removed {
                resource: name.clone(),
                reason: reason.clone(),
            });
            // The server must not call it ready any longer. If the config were changed
            // back, nobody would create it again.
            let forgotten = self.records.forget(name).await;
            forgotten.map_err(NotSetUp::Records)?;
            match reason {
                Reason::NotInConfig => report.add(name.clone(), kind.clone(), Action::Removed),
                // It is done when it is there again.
                Reason::Rebuilt(_) => {}
            }
        }

        let mut given = Given::new(&self.adapters);
        let mut is_any_new = false;
        for step in steps {
            let (stored, action) = match step {
                Step::Create { declared, action } => {
                    is_any_new = true;
                    let name = declared.name.outside(project, environment);
                    let leftovers = &mut report.leftovers;
                    let recorded = self.record(declared, &name, &given, &folders, leftovers);
                    (recorded.await?, action)
                }
                Step::Keep {
                    mut stored,
                    declared,
                    settings,
                } => {
                    // A new resource has new values, which this one may need.
                    if is_any_new {
                        stored.state = self.state(&stored.record.name).await?;
                    }
                    let secrets = declared.secrets_when_kept(stored.state, &given);
                    let secrets = secrets.map_err(not_finished(&stored))?;
                    self.update(&mut stored, settings, secrets).await?;
                    let action = match stored.state {
                        ResourceState::Ready => Action::Kept,
                        ResourceState::Creating => Action::Finished,
                        ResourceState::Renewing => Action::Renewed,
                    };
                    (*stored, action)
                }
            };
            let leftovers = &mut report.leftovers;
            self.finish(&stored, &folders, leftovers).await?;
            let ResourceRecord { name, kind, .. } = &stored.record;
            report.add(name.clone(), kind.clone(), action);
            given.add(stored);
        }
        Ok(())
    }

    /// The state that the resource is in by now.
    async fn state(&self, name: &ResourceName) -> Result<ResourceState, NotSetUp<R::Error>> {
        let recorded = self.records.read().await.map_err(NotSetUp::Records)?;
        let stored = recorded.into_iter().find(|r| r.record.name == *name);
        let stored = stored.ok_or(NotSetUp::EnvironmentGone)?;
        Ok(stored.state)
    }

    /// Plans the resource, and records it before anything of it is there.
    async fn record(
        &self,
        declared: Declared,
        name: &str,
        given: &Given<'_>,
        folders: &Folders,
        leftovers: &mut Vec<Leftover>,
    ) -> Result<StoredResource, NotSetUp<R::Error>> {
        let not_created = not_created(&declared.name);
        let filled = declared.fill(given).map_err(&not_created)?;
        let (kind, values) = (&declared.kind, filled.values());
        let folder = folders.of(&declared.name).map_err(&not_created)?;
        let settings = &declared.settings;
        let planned = self.adapters.plan(kind, settings, &values, name, folder);
        let Plan { record, wanted } = planned.await.map_err(&not_created)?;
        let hosts = declared.hosts(|setting| self.adapters.is_place(kind, setting));
        if !hosts.is_empty() {
            // An earlier one can still be there, when its server did not run as it was removed and
            // keeps its data in a folder. This has to come before the record, because one that is
            // recorded is finished and keeps what it has.
            let removed = self.adapters.remove(kind, &record, &values).await;
            let parts = removed.map_err(&not_created)?.into_iter();
            leftovers.extend(parts.map(|part| Leftover::Part {
                resource: declared.name.clone(),
                part,
            }));
        }
        let details = Details::new(record, &declared, hosts).to_json();
        let details = details.map_err(&not_created)?;

        let secrets = filled.secrets();
        let record = ResourceRecord {
            settings: declared.settings_hash(),
            name: declared.name,
            kind: declared.kind,
            details,
            uses: declared.uses,
        };
        let recorded = self.records.record(record, wanted, secrets).await;
        recorded.map_err(NotSetUp::Records)
    }

    /// Stores the secrets as they are by now, so that a corrected password gets to
    /// whatever is done with the resource next. The record stays as it is.
    pub(super) async fn update(
        &self,
        stored: &mut StoredResource,
        settings: SettingsHash,
        secrets: Vec<ResourceSecret>,
    ) -> Result<(), NotSetUp<R::Error>> {
        let is_stored = |ResourceSecret { name, text }: &ResourceSecret| {
            let mut stored = stored.secrets.iter();
            stored.any(|known| known.name == *name && known.text.as_ref() == Some(text))
        };
        if stored.record.settings == settings && secrets.iter().all(is_stored) {
            return Ok(());
        }

        let name = &stored.record.name;
        let updated = self.records.update(name, settings.clone(), secrets.clone());
        if !updated.await.map_err(NotSetUp::Records)? {
            return Err(NotSetUp::EnvironmentGone);
        }
        stored.record.settings = settings;
        put_secrets(stored, secrets);
        Ok(())
    }

    /// Carries out the operation that was begun with the resource, from what is stored of it
    /// and the files of the worktree. One that is ready is started, in case it has stopped.
    pub(super) async fn finish(
        &self,
        stored: &StoredResource,
        folders: &Folders,
        leftovers: &mut Vec<Leftover>,
    ) -> Result<(), NotSetUp<R::Error>> {
        let ResourceRecord { name, kind, .. } = &stored.record;
        let done = async {
            let details = Details::read(&stored.record)?;
            let (record, values) = (&details.record, details.values(stored));
            let (adapters, folder) = (&self.adapters, folders.of(name)?);
            match stored.state {
                ResourceState::Ready => return adapters.start(kind, record, &values, folder).await,
                ResourceState::Creating => adapters.create(kind, record, &values, folder).await,
                ResourceState::Renewing => adapters.renew(kind, record, &values, folder).await,
            }?;
            Ok(Effect::Changed)
        };
        match done.await {
            // Nothing of it can have come back. Without a record, another `attach` may be
            // creating it anew under the same name, and that one has to stay.
            Ok(Effect::Nothing) => return Ok(()),
            Ok(Effect::Changed) => {
                let is_recorded = match stored.state {
                    // `rotate` can have called it unfinished meanwhile, and that has to stay.
                    ResourceState::Ready => self.is_recorded(name).await,
                    ResourceState::Creating | ResourceState::Renewing => {
                        self.records.finish(name).await
                    }
                };
                if is_recorded.map_err(NotSetUp::Records)? {
                    return Ok(());
                }
            }
            Err(reason) => {
                // When the server does not answer, the reason is still worth more.
                if self.is_recorded(name).await.unwrap_or(true) {
                    return Err(not_finished(stored)(reason));
                }
            }
        }
        // Whoever removed the environment can have come before the resource, or a part of
        // it, was there.
        match self.remove(stored).await {
            Ok(parts) => leftovers.extend(parts),
            Err(whole) => leftovers.push(Leftover::Whole(whole)),
        }
        Err(NotSetUp::EnvironmentGone)
    }

    async fn is_recorded(&self, name: &ResourceName) -> Result<bool, R::Error> {
        let recorded = self.records.read().await?;
        Ok(recorded.iter().any(|stored| stored.record.name == *name))
    }
}

/// Puts the secrets in place of those of the same name.
fn put_secrets(stored: &mut StoredResource, secrets: Vec<ResourceSecret>) {
    for ResourceSecret { name, text } in secrets {
        stored.secrets.retain(|known| known.name != name);
        let text = Some(text);
        stored.secrets.push(StoredResourceValue { name, text });
    }
}

fn not_created<E>(resource: &ResourceName) -> impl Fn(Failure) -> NotSetUp<E> + use<E> {
    let resource = resource.clone();
    move |reason| NotSetUp::NotCreated {
        resource: resource.clone(),
        reason,
    }
}

/// The same for a resource that is recorded, which may be there already.
pub(super) fn not_finished<E>(stored: &StoredResource) -> impl Fn(Failure) -> NotSetUp<E> + use<E> {
    let state = stored.state;
    let resource = stored.record.name.clone();
    move |reason| {
        let resource = resource.clone();
        match state {
            ResourceState::Ready => NotSetUp::NotStarted { resource, reason },
            ResourceState::Creating => NotSetUp::NotCreated { resource, reason },
            ResourceState::Renewing => NotSetUp::NotRenewed { resource, reason },
        }
    }
}

/// Looks at each resource on its own. The steps are in their order, and what is stale is in none.
fn compare_settings(
    declared: Vec<Declared>,
    recorded: Vec<StoredResource>,
) -> (Vec<Step>, Vec<Stale>) {
    let recorded = recorded.into_iter();
    let mut recorded: BTreeMap<_, _> = recorded
        .map(|stored| (stored.record.name.clone(), stored))
        .collect();
    let mut steps = Vec::new();
    let mut stale = Vec::new();
    for declared in sorted(declared) {
        let Some(stored) = recorded.remove(&declared.name) else {
            let action = Action::Created;
            steps.push(Step::Create { declared, action });
            continue;
        };
        let settings = declared.settings_hash();
        if settings.is_change_from(&stored.record.settings) {
            let reason = Reason::Rebuilt(Cause::SettingsChanged);
            stale.push(Stale { stored, reason });
            let action = Action::Rebuilt(Cause::SettingsChanged);
            steps.push(Step::Create { declared, action });
        } else {
            steps.push(Step::Keep {
                stored: Box::new(stored),
                declared,
                settings,
            });
        }
    }
    stale.extend(recorded.into_values().map(|stored| Stale {
        stored,
        reason: Reason::NotInConfig,
    }));
    (steps, stale)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::testing::{
        Event, FakeStep, GUEST, World, actions, declared, guest, name, on_pg, using_dev,
    };
    use super::*;

    const NOTHING: [&str; 0] = [];

    /// `api.pg` is created first, and `web.dev` last.
    fn three() -> Vec<Declared> {
        vec![
            declared("web.dev", json!({}), &["api.pg", "api.dev"]),
            declared("api.dev", json!({}), &["api.pg"]),
            declared("api.pg", json!({}), &[]),
        ]
    }

    fn dev(size: &str) -> Vec<Declared> {
        vec![declared("api.dev", json!({ "size": size }), &[])]
    }

    fn removed(resource: &str, reason: Reason) -> Report {
        let resource = name(resource);
        Report {
            removed: vec![Removed { resource, reason }],
            ..Report::default()
        }
    }

    #[tokio::test]
    async fn resources_are_created_once_and_in_order() {
        let world = World::new().await;
        let report = world.set_up(three()).await.unwrap();
        let created = ["api.dev created", "api.pg created", "web.dev created"];
        assert_eq!(actions(&report), created);
        assert_eq!(
            world.take_log(),
            [
                "plan api_pg",
                "create api_pg",
                "plan api_dev",
                "create api_dev",
                "plan web_dev",
                "create web_dev",
            ]
        );
        let ready = ["api.dev ready", "api.pg ready", "web.dev ready"];
        assert_eq!(world.recorded().await, ready);

        let report = world.set_up(three()).await.unwrap();
        let kept = ["api.dev kept", "api.pg kept", "web.dev kept"];
        assert_eq!(actions(&report), kept);
        assert_eq!(world.take_log(), NOTHING);
    }

    #[tokio::test]
    async fn a_failed_check_changes_nothing() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        let before = (world.recorded().await, world.files());
        world.take_log();

        let mut wanted = dev("2");
        wanted.push(declared("web.dev", json!({"size": "web"}), &[]));
        world.fail(FakeStep::Check, "web");
        let (report, error) = *world.set_up(wanted).await.unwrap_err();
        assert_eq!(report, Report::default());
        assert!(
            matches!(&error, NotSetUp::NotCreated { resource, reason }
                if *resource == name("web.dev") && reason.to_string() == "no Check"),
            "{error:?}"
        );
        assert_eq!(world.take_log(), NOTHING);
        assert_eq!((world.recorded().await, world.files()), before);
    }

    #[tokio::test]
    async fn a_suspended_environment_runs_before_something_in_it_is_created_or_removed() {
        let pg = |size: &str| declared("api.pg", json!({ "size": size }), &[]);
        for (wanted, log) in [
            (
                vec![pg("1")],
                ["resume api_pg", "resume api_dev", "remove api_dev"].as_slice(),
            ),
            (
                vec![pg("1"), on_pg("api.dev"), on_pg("api.test")],
                &[
                    "resume api_pg",
                    "resume api_dev",
                    "plan api_test",
                    "remove api_test",
                    "create api_test",
                ],
            ),
            // These need nothing that is there.
            (vec![], &["remove api_dev", "remove api_pg"]),
            (
                vec![
                    pg("1"),
                    on_pg("api.dev"),
                    declared("web.dev", json!({}), &[]),
                ],
                &[
                    "start api_pg",
                    "start api_dev",
                    "plan web_dev",
                    "create web_dev",
                ],
            ),
        ] {
            let world = World::new().await;
            let before = vec![pg("1"), on_pg("api.dev")];
            world.set_up(before).await.unwrap();
            world.resources.suspend().await.unwrap();
            world.take_log();
            if wanted.is_empty() {
                // Its server has stopped.
                world.fail(FakeStep::Remove, "api_dev");
            }

            world.set_up(wanted).await.unwrap();
            assert_eq!(world.take_log(), log);
            let suspension = world.resources.records.suspension().await;
            assert_eq!(suspension.unwrap(), None);
        }
    }

    #[tokio::test]
    async fn what_cannot_be_resumed_does_not_keep_attach_from_putting_it_right() {
        let world = World::new().await;
        let pg = || declared("api.pg", json!({}), &[]);
        world.set_up(vec![pg()]).await.unwrap();
        world.resources.suspend().await.unwrap();
        world.fail(FakeStep::Resume, "api_pg");

        let mut not_resumed = None;
        let lock = world.resources.records.lock().await.unwrap();
        let wanted = vec![pg(), on_pg("api.dev")];
        let folders = world.folders();
        let prepared = world
            .resources
            .prepare(lock, wanted, folders, &mut not_resumed);
        prepared.await.unwrap();
        assert!(
            matches!(&not_resumed, Some(NotSetUp::NotStarted { resource, .. })
                if *resource == name("api.pg")),
            "{not_resumed:?}"
        );
        world.set_up(vec![pg(), on_pg("api.dev")]).await.unwrap();
        let ready = ["api.dev ready", "api.pg ready"];
        assert_eq!(world.recorded().await, ready);
    }

    #[tokio::test]
    async fn the_next_run_goes_on_where_one_failed() {
        for (step, recorded, log) in [
            (
                FakeStep::Plan,
                ["api.pg ready"].as_slice(),
                ["plan api_dev", "create api_dev"].as_slice(),
            ),
            (
                FakeStep::Create,
                &["api.dev unfinished", "api.pg ready"],
                &["create api_dev"],
            ),
            (
                FakeStep::CreateHalf,
                &["api.dev unfinished", "api.pg ready"],
                &["create api_dev"],
            ),
        ] {
            let world = World::new().await;
            world.fail(step, "api_dev");
            let (_, error) = *world.set_up(three()).await.unwrap_err();
            assert!(
                matches!(&error, NotSetUp::NotCreated { resource, .. }
                    if *resource == name("api.dev")),
                "{error:?}"
            );
            assert_eq!(world.recorded().await, recorded, "{step:?}");
            world.take_log();

            world.set_up(three()).await.unwrap();
            let expected = [log, &["plan web_dev", "create web_dev"]].concat();
            assert_eq!(world.take_log(), expected, "{step:?}");
            let ready = ["api.dev ready", "api.pg ready", "web.dev ready"];
            assert_eq!(world.recorded().await, ready);
            assert_eq!(world.files().len(), 3, "{:?}", world.files());
        }
    }

    #[tokio::test]
    async fn resources_that_have_stopped_are_started_in_order_and_keep_their_data() {
        let two = || three().split_off(1);
        let files = ["local/api_dev", "local/api_pg"];
        let world = World::new().await;
        world.set_up(two()).await.unwrap();
        for file in files {
            world.add_data(file, "of the app");
        }
        let running = files.map(|file| world.content(file));
        for file in files {
            world.stop(file);
        }
        let stopped = files.map(|file| world.content(file));
        world.take_log();

        // `api.dev` uses the one that cannot be started.
        world.fail(FakeStep::Start, "api_pg");
        let (report, error) = *world.set_up(two()).await.unwrap_err();
        assert!(
            matches!(&error, NotSetUp::NotStarted { resource, reason }
                if *resource == name("api.pg") && reason.to_string() == "no Start"),
            "{error:?}"
        );
        assert_eq!(report, Report::default());
        assert_eq!(world.recorded().await, ["api.dev ready", "api.pg ready"]);
        assert_eq!(files.map(|file| world.content(file)), stopped);

        // `web.dev` is new, and uses both.
        let report = world.set_up(three()).await.unwrap();
        let expected = ["api.dev kept", "api.pg kept", "web.dev created"];
        assert_eq!(actions(&report), expected);
        let log = [
            "start api_pg",
            "start api_dev",
            "plan web_dev",
            "create web_dev",
        ];
        assert_eq!(world.take_log(), log);
        assert_eq!(files.map(|file| world.content(file)), running);
    }

    #[tokio::test]
    async fn a_running_resource_that_another_attach_makes_anew_is_left_alone() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        let [stored] = world.stored().await.try_into().unwrap();
        // The other one has removed the old one, and has not recorded the new one yet.
        let records = &world.resources.records;
        records.forget(&name("api.dev")).await.unwrap();

        let mut leftovers = Vec::new();
        let folders = world.folders();
        let finished = world.resources.finish(&stored, &folders, &mut leftovers);
        finished.await.unwrap();
        assert_eq!(world.files(), ["local/api_dev"]);
    }

    #[tokio::test]
    async fn a_resource_uses_the_files_of_the_worktree_and_is_removed_without_it() {
        let world = World::new().await;
        let dev = || vec![declared("api.dev", json!({"file": "seed"}), &[])];
        world.write("apps/api/seed", "first");
        world.set_up(dev()).await.unwrap();
        assert!(world.content("local/api_dev").ends_with("\nfile first"));

        world.move_worktree();
        world.write("apps/api/seed", "second");
        let report = world.set_up(dev()).await.unwrap();
        assert_eq!(actions(&report), ["api.dev kept"]);
        assert!(world.content("local/api_dev").ends_with("\nfile second"));

        world.delete_worktree();
        assert_eq!(world.take_down().await.unwrap(), []);
        assert_eq!(world.files(), NOTHING);
    }

    #[tokio::test]
    async fn an_unfinished_resource_is_finished_where_it_was_begun() {
        let world = World::new().await;
        // The command dies after the server has recorded the resource.
        world.meanwhile("record api.dev", Event::LoseAnswer);
        assert!(world.set_up(dev("1")).await.is_err());
        assert_eq!(world.recorded().await, ["api.dev unfinished"]);

        // In this shell, the settings lead to a server that cannot be used.
        world.use_server("other");
        world.fail(FakeStep::Check, "");
        world.set_up(dev("1")).await.unwrap();
        assert_eq!(world.files(), ["local/api_dev"]);
    }

    #[tokio::test]
    async fn a_secret_gets_to_the_adapter_and_into_no_record() {
        let world = World::new().await;
        let settings = json!({"server": {"password": "${vault.PG_ADMIN}"}});
        let dev = || vec![declared("api.dev", settings.clone(), &[])];
        world.fail(FakeStep::Create, "api_dev");
        assert!(world.set_up(dev()).await.is_err());
        // The second run has only what the server kept.
        world.set_up(dev()).await.unwrap();

        let [stored] = world.stored().await.try_into().unwrap();
        let details = stored.record.details.to_string();
        assert!(details.contains("server.password"), "{details}");
        let token = stored.values[0].text.as_ref().unwrap().as_str();
        let content = world.content("local/api_dev");
        for secret in ["the secret of ${vault.PG_ADMIN}", token] {
            assert!(content.contains(secret), "{content}");
            assert!(!details.contains(secret), "{details}");
        }
    }

    #[tokio::test]
    async fn a_corrected_secret_is_used_and_kept() {
        let with = |password: &str| {
            let settings = json!({"server": {"password": password}});
            vec![declared("api.dev", settings, &[])]
        };
        let world = World::new().await;
        world.fail(FakeStep::Create, "api_dev");
        assert!(world.set_up(with("wrong")).await.is_err());
        world.take_log();

        // The second one is ready by then, and is left alone.
        for (password, action, log) in [
            ("right", "api.dev finished", ["create api_dev"].as_slice()),
            ("newer", "api.dev kept", &[]),
        ] {
            let report = world.set_up(with(password)).await.unwrap();
            assert_eq!(actions(&report), [action]);
            assert_eq!(world.take_log(), log);
            let [stored] = world.stored().await.try_into().unwrap();
            let secret = stored.secrets[0].text.as_ref().unwrap();
            assert_eq!(secret.as_str(), password);
            assert!(world.content("local/api_dev").contains("password right"));
        }
    }

    #[tokio::test]
    async fn a_new_resource_gets_the_output_that_a_corrected_secret_makes() {
        let world = World::new().await;
        let dev = |password: &str| {
            let settings = json!({"server": {"password": password}});
            declared("api.dev", settings, &[])
        };
        world.set_up(vec![dev("stale-pw")]).await.unwrap();

        // The check fails if it sees the password that is stored.
        world.fail(FakeStep::Check, "stale-pw");
        let wanted = vec![dev("fresh-pw"), using_dev("api.web", 1)];
        let report = world.set_up(wanted).await.unwrap();
        assert_eq!(actions(&report), ["api.dev kept", "api.web created"]);
        let content = world.content("local/api_web");
        assert!(content.contains(":fresh-pw@local"), "{content}");
    }

    #[tokio::test]
    async fn a_ready_resource_is_kept_when_what_it_uses_cannot_be_told() {
        let world = World::new().await;
        let wanted = || vec![declared("api.dev", json!({}), &[]), using_dev("api.app", 1)];
        world.set_up(wanted()).await.unwrap();
        world.take_log();

        world.lose_key();
        let report = world.set_up(wanted()).await.unwrap();
        assert_eq!(actions(&report), ["api.app kept", "api.dev kept"]);
        assert_eq!(world.take_log(), NOTHING);
    }

    #[tokio::test]
    async fn a_hash_of_another_form_is_replaced_and_rebuilds_nothing() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        let [stored] = world.stored().await.try_into().unwrap();
        let current = stored.record.settings.clone();
        let mut record = stored.record;
        record.settings.form = 0;
        record.settings.hash = "another".to_owned();
        world.record(record).await;
        let records = &world.resources.records;
        assert!(records.finish(&name("api.dev")).await.unwrap());
        world.take_log();

        let report = world.set_up(dev("1")).await.unwrap();
        assert_eq!(actions(&report), ["api.dev kept"]);
        assert_eq!(world.take_log(), NOTHING);
        assert_eq!(world.stored().await[0].record.settings, current);
    }

    #[tokio::test]
    async fn a_resource_with_other_settings_is_created_from_scratch() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        let before = world.content("local/api_dev");
        world.take_log();

        let report = world.set_up(dev("2")).await.unwrap();
        assert_eq!(actions(&report), ["api.dev rebuilt"]);
        assert_eq!(
            world.take_log(),
            ["remove api_dev", "plan api_dev", "create api_dev"]
        );
        // It has another size, and its token is new.
        let after = world.content("local/api_dev");
        let lines = before.lines().zip(after.lines());
        assert!(lines.clone().count() >= 2);
        assert!(lines.clone().all(|(old, new)| old != new), "{after}");
    }

    #[tokio::test]
    async fn what_is_inside_of_a_resource_is_rebuilt_with_it() {
        let world = World::new().await;
        // `app` is on the server that `db` names, and `log` only uses `pg`.
        let wanted = |size: &str| {
            vec![
                guest("api.app", "api.db"),
                guest("api.db", "api.pg"),
                declared("api.log", json!({}), &["api.pg"]),
                declared("api.pg", json!({ "size": size }), &[]),
            ]
        };
        world.set_up(wanted("1")).await.unwrap();
        world.take_log();

        let report = world.set_up(wanted("2")).await.unwrap();
        let rebuilt = ["api.app rebuilt", "api.db rebuilt", "api.log renewed"];
        assert_eq!(actions(&report)[..3], rebuilt);
        let reasons = report.removed.iter().map(|removed| &removed.reason);
        let gone_with_pg = Reason::Rebuilt(Cause::HostRemoved(name("api.pg")));
        let changed = Reason::Rebuilt(Cause::SettingsChanged);
        assert_eq!(
            reasons.collect::<Vec<_>>(),
            [&gone_with_pg, &gone_with_pg, &changed]
        );
        assert_eq!(
            world.take_log(),
            [
                "remove api_app",
                "remove api_db",
                "remove api_pg",
                "plan api_pg",
                "create api_pg",
                "plan api_db",
                "remove api_db",
                "create api_db",
                "plan api_app",
                "remove api_app",
                "create api_app",
                "renew api_log",
            ]
        );
    }

    #[tokio::test]
    async fn what_is_on_a_server_that_wtctl_does_not_run_is_kept() {
        let world = World::new().await;
        let db = |size: &str| Declared {
            kind: GUEST.to_owned(),
            ..declared("api.db", json!({ "size": size }), &[])
        };
        let wanted = |size| vec![db(size), guest("api.app", "api.db")];
        world.set_up(wanted("1")).await.unwrap();

        let report = world.set_up(wanted("2")).await.unwrap();
        assert_eq!(actions(&report), ["api.app renewed", "api.db rebuilt"]);
    }

    #[tokio::test]
    async fn where_a_resource_was_created_says_what_it_goes_with() {
        let world = World::new().await;
        let app = || guest("api.app", "api.db");
        let pg = declared("api.pg", json!({}), &[]);
        let wanted = vec![app(), guest("api.db", "api.pg"), pg];
        world.set_up(wanted).await.unwrap();

        // The settings of `app` are the same, and it was in the container all the same.
        let db = Declared {
            kind: GUEST.to_owned(),
            ..declared("api.db", json!({}), &[])
        };
        let report = world.set_up(vec![app(), db]).await.unwrap();
        assert_eq!(
            actions(&report),
            ["api.app rebuilt", "api.db rebuilt", "api.pg removed"]
        );
    }

    #[tokio::test]
    async fn what_went_with_its_host_is_created_by_the_next_run() {
        let world = World::new().await;
        let wanted = |size: &str| {
            let pg = declared("api.pg", json!({ "size": size }), &[]);
            vec![guest("api.db", "api.pg"), pg]
        };
        world.set_up(wanted("1")).await.unwrap();
        world.fail(FakeStep::Create, "api_pg");
        assert!(world.set_up(wanted("2")).await.is_err());
        assert_eq!(world.recorded().await, ["api.pg unfinished"]);

        let report = world.set_up(wanted("2")).await.unwrap();
        assert_eq!(actions(&report), ["api.db created", "api.pg finished"]);
    }

    #[tokio::test]
    async fn settings_that_are_changed_back_after_the_removal_create_the_resource() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        world.fail(FakeStep::Plan, "api_dev");
        let (report, _) = *world.set_up(dev("2")).await.unwrap_err();
        assert_eq!(
            report,
            removed("api.dev", Reason::Rebuilt(Cause::SettingsChanged))
        );
        assert_eq!(world.files(), NOTHING);

        world.set_up(dev("1")).await.unwrap();
        assert_eq!(world.files(), ["local/api_dev"]);
        assert_eq!(world.recorded().await, ["api.dev ready"]);
    }

    #[tokio::test]
    async fn what_the_config_no_longer_has_is_removed_in_the_reverse_order() {
        let world = World::new().await;
        world.set_up(three()).await.unwrap();
        world.take_log();

        let report = world.set_up(Vec::new()).await.unwrap();
        let gone = report.removed.iter();
        let gone: Vec<_> = gone.map(|r| (r.resource.to_string(), &r.reason)).collect();
        let expected = ["web.dev", "api.dev", "api.pg"];
        let expected = expected.map(|name| (name.to_owned(), &Reason::NotInConfig));
        assert_eq!(gone, expected);
        let gone = ["api.dev removed", "api.pg removed", "web.dev removed"];
        assert_eq!(actions(&report), gone);
        assert_eq!(
            world.take_log(),
            ["remove web_dev", "remove api_dev", "remove api_pg"]
        );
        assert_eq!(world.recorded().await, NOTHING);
    }

    #[tokio::test]
    async fn a_resource_that_cannot_be_removed_keeps_its_record() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        let before = world.stored().await;

        for wanted in [dev("2"), Vec::new()] {
            world.fail(FakeStep::Remove, "api_dev");
            let (_, error) = *world.set_up(wanted).await.unwrap_err();
            let NotSetUp::NotRemoved(unremovable) = error else {
                panic!("{error:?}");
            };
            assert_eq!(unremovable.resource, name("api.dev"));
            assert!(unremovable.description.ends_with("_api_dev on local"));
            assert_eq!(world.stored().await, before);
        }
    }

    #[tokio::test]
    async fn a_part_that_has_to_stay_does_not_stop_a_rebuild() {
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        world.use_by_the_app("local/api_dev");

        let report = world.set_up(dev("2")).await.unwrap();
        let [leftover] = report.leftovers.try_into().unwrap();
        assert_eq!(leftover.resource(), &name("api.dev"));
        let shown = leftover.to_string();
        assert!(shown.contains("api_dev on local, because of the file"));
        assert_eq!(world.recorded().await, ["api.dev ready"]);
    }

    #[tokio::test]
    async fn nothing_stays_when_the_environment_is_removed_meanwhile() {
        let world = World::new().await;
        world.meanwhile("finish api.dev", Event::RemoveEnvironment);
        let (report, error) = *world.set_up(dev("1")).await.unwrap_err();
        assert!(matches!(error, NotSetUp::EnvironmentGone));
        assert_eq!(world.files(), NOTHING);
        assert_eq!(report, Report::default());

        // One that then cannot be removed is known to nobody else.
        let world = World::new().await;
        world.meanwhile("finish api.dev", Event::RemoveEnvironment);
        world.fail(FakeStep::Remove, "api_dev");
        let (report, error) = *world.set_up(dev("1")).await.unwrap_err();
        assert!(matches!(error, NotSetUp::EnvironmentGone));
        assert!(matches!(report.leftovers.as_slice(), [Leftover::Whole(_)]));

        // The adapter fails, and a part is there that the other command did not find.
        let world = World::new().await;
        world.fail(FakeStep::CreateHalf, "api_dev");
        assert!(world.set_up(dev("1")).await.is_err());
        let [stored] = world.stored().await.try_into().unwrap();
        world.fail(FakeStep::CreateHalf, "api_dev");
        world.meanwhile("read", Event::RemoveEnvironment);
        let mut leftovers = Vec::new();
        let folders = world.folders();
        let finished = world.resources.finish(&stored, &folders, &mut leftovers);
        assert!(matches!(finished.await, Err(NotSetUp::EnvironmentGone)));
        assert_eq!(world.files(), NOTHING);
        assert_eq!(leftovers, []);

        // Starting a resource can bring back what the other command has removed.
        let world = World::new().await;
        world.set_up(dev("1")).await.unwrap();
        world.stop("local/api_dev");
        let [stored] = world.stored().await.try_into().unwrap();
        world.meanwhile("read", Event::RemoveEnvironment);
        let finished = world.resources.finish(&stored, &folders, &mut leftovers);
        assert!(matches!(finished.await, Err(NotSetUp::EnvironmentGone)));
        assert_eq!(world.files(), NOTHING);
        assert_eq!(leftovers, []);
    }
}
