use wtctl_adapters::Failure;
use wtctl_model::{ResourceName, ResourceState, StoredResource, Suspension};

use super::order::sorted;
use super::set_up::not_finished;
use super::{Details, Folders, NotSetUp, Resources, SuspensionRecords};

/// What came of suspending an environment.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Suspended {
    /// There is none when the environment has nothing that can stop.
    pub(crate) suspension: Option<Suspension>,
    /// Those that can stop, sorted by name.
    pub(crate) resources: Vec<StoppedResource>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StoppedResource {
    pub(crate) name: ResourceName,
    pub(crate) kind: String,
}

/// Why an environment is not suspended, or not all of it.
#[derive(Debug)]
pub(crate) enum NotSuspended<E> {
    /// The server did not do what it was asked.
    Records(E),
    /// These may still run, and there is at least one. All others have stopped.
    NotStopped(Vec<NotStopped>),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NotStopped {
    pub(crate) resource: ResourceName,
    pub(crate) reason: Failure,
}

/// The environment was suspended, and runs again.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Resumed {
    /// Only `attach` may finish these, so they were left alone.
    pub(crate) unfinished: Vec<ResourceName>,
}

impl<R: SuspensionRecords> Resources<R> {
    /// Stops every resource that can stop, each before those it uses. One that cannot be stopped
    /// does not keep the others running. When it is cut short, the next run goes on from there.
    pub(crate) async fn suspend(&self) -> Result<Suspended, NotSuspended<R::Error>> {
        let records = &self.records;
        let _lock = records.lock().await.map_err(NotSuspended::Records)?;
        // This also finds out whether the environment is still there.
        let before = records.suspension().await;
        let before = before.map_err(NotSuspended::Records)?;
        let mut stored = records.read().await.map_err(NotSuspended::Records)?;
        stored.retain(|stored| self.adapters.can_stop(&stored.record.kind));
        if stored.is_empty() {
            return Ok(Suspended {
                suspension: before,
                resources: Vec::new(),
            });
        }

        // After a crash, the record says at worst that something has stopped which still runs.
        let begun = records.begin_suspension().await;
        begun.map_err(NotSuspended::Records)?;
        let mut resources = Vec::new();
        let mut failures = Vec::new();
        for stored in sorted(stored).into_iter().rev() {
            if let Err(reason) = self.stop(&stored).await {
                let resource = stored.record.name.clone();
                failures.push(NotStopped { resource, reason });
            }
            resources.push(StoppedResource {
                name: stored.record.name,
                kind: stored.record.kind,
            });
        }
        if !failures.is_empty() {
            return Err(NotSuspended::NotStopped(failures));
        }
        let suspension = records.finish_suspension().await;
        resources.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Suspended {
            suspension: Some(suspension.map_err(NotSuspended::Records)?),
            resources,
        })
    }

    async fn stop(&self, stored: &StoredResource) -> Result<(), Failure> {
        let details = Details::read(&stored.record)?;
        let kind = &stored.record.kind;
        self.adapters.stop(kind, &details.record).await
    }

    /// Starts what `suspend` has stopped, from the records alone. There is nothing when the
    /// environment is not suspended, or no longer.
    pub(crate) async fn resume(
        &self,
        folders: &Folders,
    ) -> Result<Option<Resumed>, NotSetUp<R::Error>> {
        let _lock = self.records.lock().await.map_err(NotSetUp::Records)?;
        self.resume_locked(folders).await
    }

    /// The same for a caller that has the lock.
    pub(in crate::orchestrator) async fn resume_locked(
        &self,
        folders: &Folders,
    ) -> Result<Option<Resumed>, NotSetUp<R::Error>> {
        if !self.begin_to_resume().await? {
            return Ok(None);
        }
        let recorded = self.records.read().await.map_err(NotSetUp::Records)?;
        let mut unfinished = Vec::new();
        for stored in sorted(recorded) {
            match stored.state {
                ResourceState::Ready => {}
                ResourceState::Creating | ResourceState::Renewing => {
                    unfinished.push(stored.record.name);
                    continue;
                }
            }
            // Without its namespace, nobody can tell where its files are, and the next `attach`
            // removes it.
            let Ok(folder) = folders.of(&stored.record.name) else {
                continue;
            };
            let resumed = async {
                let details = Details::read(&stored.record)?;
                let (kind, values) = (&stored.record.kind, details.values(&stored));
                let resumed = self.adapters.resume(kind, &details.record, &values, folder);
                resumed.await
            };
            resumed.await.map_err(not_finished(&stored))?;
        }
        self.end_suspension().await?;
        Ok(Some(Resumed { unfinished }))
    }

    /// Returns whether the environment is suspended. From then on, any part of it can run, so the
    /// suspension no longer counts as finished.
    pub(super) async fn begin_to_resume(&self) -> Result<bool, NotSetUp<R::Error>> {
        let suspension = self.records.suspension().await;
        if suspension.map_err(NotSetUp::Records)?.is_none() {
            return Ok(false);
        }
        let begun = self.records.begin_suspension().await;
        begun.map_err(NotSetUp::Records)?;
        Ok(true)
    }

    pub(super) async fn end_suspension(&self) -> Result<(), NotSetUp<R::Error>> {
        let ended = self.records.end_suspension().await;
        ended.map_err(NotSetUp::Records)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::testing::{FakeStep, World, declared, name};
    use super::super::{Declared, Records};
    use super::*;

    const NOTHING: [&str; 0] = [];
    const FILES: [&str; 3] = ["local/api_dev", "local/api_pg", "local/web_dev"];

    /// `api.pg` is started first, and `web.dev` last.
    fn three() -> Vec<Declared> {
        vec![
            declared("web.dev", json!({}), &["api.pg", "api.dev"]),
            declared("api.dev", json!({}), &["api.pg"]),
            declared("api.pg", json!({}), &[]),
        ]
    }

    /// An environment with the three resources, which have data.
    async fn attached() -> World {
        let world = World::new().await;
        world.set_up(three()).await.unwrap();
        for file in FILES {
            world.add_data(file, "of the app");
        }
        world.take_log();
        world
    }

    fn contents(world: &World) -> [String; 3] {
        FILES.map(|file| world.content(file))
    }

    async fn suspension(world: &World) -> Option<Suspension> {
        world.resources.records.suspension().await.unwrap()
    }

    async fn is_finished(world: &World) -> Option<bool> {
        suspension(world).await.map(|it| it.finished)
    }

    #[tokio::test]
    async fn what_was_stopped_in_reverse_is_resumed_in_order_with_its_data() {
        let world = attached().await;
        let running = contents(&world);

        let suspended = world.resources.suspend().await.unwrap();
        assert_eq!(suspended.suspension, suspension(&world).await);
        let names = suspended.resources.into_iter().map(|r| r.name);
        let expected = ["api.dev", "api.pg", "web.dev"].map(name);
        assert_eq!(names.collect::<Vec<_>>(), expected);
        assert_eq!(is_finished(&world).await, Some(true));
        let log = ["stop web_dev", "stop api_dev", "stop api_pg"];
        assert_eq!(world.take_log(), log);
        assert!(contents(&world).iter().zip(&running).all(|(a, b)| a != b));

        let folders = world.folders();
        let resumed = world.resources.resume(&folders).await.unwrap();
        assert_eq!(resumed.unwrap().unfinished, []);
        let log = ["resume api_pg", "resume api_dev", "resume web_dev"];
        assert_eq!(world.take_log(), log);
        assert_eq!(contents(&world), running);
        assert_eq!(suspension(&world).await, None);

        assert_eq!(world.resources.resume(&folders).await.unwrap(), None);
        assert_eq!(world.take_log(), NOTHING);
    }

    #[tokio::test]
    async fn one_that_cannot_be_stopped_does_not_keep_the_others_running() {
        let world = attached().await;
        world.fail(FakeStep::Stop, "api_dev");
        let failed = world.resources.suspend().await.unwrap_err();
        let NotSuspended::NotStopped(failures) = failed else {
            panic!("{failed:?}");
        };
        let names: Vec<_> = failures.iter().map(|failed| &failed.resource).collect();
        assert_eq!(names, [&name("api.dev")]);
        let log = ["stop web_dev", "stop api_dev", "stop api_pg"];
        assert_eq!(world.take_log(), log);
        assert_eq!(is_finished(&world).await, Some(false));

        world.resources.suspend().await.unwrap();
        assert_eq!(is_finished(&world).await, Some(true));
    }

    #[tokio::test]
    async fn resuming_leaves_to_attach_what_only_attach_may_do() {
        let world = World::new().await;
        world.set_up(three()).await.unwrap();
        world.record(world.record_of("api.late")).await;
        // The config has no such namespace any more.
        world.record(world.record_of("gone.dev")).await;
        let records = &world.resources.records;
        assert!(records.finish(&name("gone.dev")).await.unwrap());
        world.resources.suspend().await.unwrap();
        world.take_log();

        let resumed = world.resources.resume(&world.folders()).await.unwrap();
        assert_eq!(resumed.unwrap().unfinished, [name("api.late")]);
        let log = ["resume api_pg", "resume api_dev", "resume web_dev"];
        assert_eq!(world.take_log(), log);
        assert_eq!(suspension(&world).await, None);
    }

    #[tokio::test]
    async fn an_environment_that_cannot_be_resumed_stays_suspended_until_it_can() {
        let world = attached().await;
        let running = contents(&world);
        world.resources.suspend().await.unwrap();
        let folders = world.folders();

        world.fail(FakeStep::Resume, "api_dev");
        let failed = world.resources.resume(&folders).await.unwrap_err();
        assert!(
            matches!(&failed, NotSetUp::NotStarted { resource, .. } if *resource == name("api.dev")),
            "{failed:?}"
        );
        assert_eq!(is_finished(&world).await, Some(false));

        world.resources.suspend().await.unwrap();
        world.fail(FakeStep::Start, "api_dev");
        assert!(world.set_up(three()).await.is_err());
        assert_eq!(is_finished(&world).await, Some(false));

        world.set_up(three()).await.unwrap();
        assert_eq!(suspension(&world).await, None);
        assert_eq!(contents(&world), running);
    }

    #[tokio::test]
    async fn nothing_is_left_of_an_environment_that_is_removed_while_it_is_resumed() {
        let world = attached().await;
        world.resources.suspend().await.unwrap();
        let folders = world.folders();

        let (resumed, leftovers) =
            tokio::join!(world.resources.resume(&folders), world.take_down());
        assert!(resumed.unwrap().is_some());
        assert_eq!(leftovers.unwrap(), []);
        assert_eq!(world.files(), NOTHING);
        assert!(!world.has_environment().await);

        // The other way round, the command that waited finds nothing to start.
        let world = attached().await;
        world.resources.suspend().await.unwrap();
        world.take_log();
        let (leftovers, resumed) =
            tokio::join!(world.take_down(), world.resources.resume(&folders));
        assert_eq!(leftovers.unwrap(), []);
        assert!(resumed.is_err());
        let log = ["remove web_dev", "remove api_dev", "remove api_pg"];
        assert_eq!(world.take_log(), log);
        assert_eq!(world.files(), NOTHING);
    }
}
