use super::order::sorted;
use super::{Leftover, Records, Resources};

impl<R: Records> Resources<R> {
    /// Removes every resource, and then the environment. A resource that cannot be removed
    /// does not stop it, and is forgotten with the environment. What stays is added to
    /// `leftovers`, also when this fails. Nothing of a suspended environment is started for it.
    pub(crate) async fn take_down(
        &self,
        leftovers: &mut Vec<Leftover>,
    ) -> Result<R::Dropped, R::Error> {
        let _lock = self.records.lock().await?;
        // The names would not do. Another command can have created one of them anew, in
        // another place than the one that a warning names.
        let mut left = Vec::new();
        loop {
            let recorded = sorted(self.records.read().await?);
            let all: Vec<_> = recorded.iter().collect();
            for stored in recorded.iter().rev() {
                if left.contains(&stored.record) {
                    continue;
                }
                match self.remove_among(stored, &all).await {
                    Ok(parts) => {
                        leftovers.extend(parts);
                        self.records.forget(&stored.record.name).await?;
                    }
                    Err(whole) => {
                        leftovers.push(Leftover::Whole(whole));
                        left.push(stored.record.clone());
                    }
                }
            }
            // Another command can have recorded one more since.
            if let Some(dropped) = self.records.drop_environment(&left).await? {
                return Ok(dropped);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::testing::{Event, FakeStep, World, declared, name, on_pg};
    use super::super::{Declared, Unremovable};
    use super::*;

    fn two() -> Vec<Declared> {
        vec![
            declared("api.dev", json!({}), &["web.pg"]),
            declared("web.pg", json!({}), &[]),
        ]
    }

    #[tokio::test]
    async fn a_resource_that_cannot_be_removed_is_named_and_does_not_stop_the_others() {
        let world = World::new().await;
        world.set_up(two()).await.unwrap();
        world.take_log();
        world.fail(FakeStep::Remove, "api_dev");

        let leftovers = world.take_down().await.unwrap();
        let [leftover] = leftovers.try_into().unwrap();
        assert_eq!(leftover.resource(), &name("api.dev"));
        let shown = leftover.to_string();
        assert!(shown.ends_with("_api_dev on local, because no Remove"));
        assert_eq!(world.take_log(), ["remove api_dev", "remove web_pg"]);
        assert_eq!(world.files(), ["local/api_dev"]);
        assert!(!world.has_environment().await);
    }

    #[tokio::test]
    async fn what_cannot_be_removed_goes_with_the_one_that_it_is_inside_of() {
        for host_fails in [false, true] {
            let world = World::new().await;
            let wanted = vec![on_pg("api.dev"), declared("api.pg", json!({}), &[])];
            world.set_up(wanted).await.unwrap();
            world.resources.suspend().await.unwrap();
            world.take_log();
            world.fail(FakeStep::Remove, "api_dev");
            if host_fails {
                world.fail(FakeStep::Remove, "api_pg");
            }

            let leftovers = world.take_down().await.unwrap();
            let left: Vec<_> = leftovers.iter().map(Leftover::resource).collect();
            let pg = name("api.pg");
            assert_eq!(left, if host_fails { vec![&pg] } else { vec![] });
            assert_eq!(world.take_log(), ["remove api_dev", "remove api_pg"]);
            assert!(!world.has_environment().await);
        }
    }

    #[tokio::test]
    async fn a_kind_that_nobody_knows_cannot_be_removed() {
        let world = World::new().await;
        let mut record = world.record_of("api.dev");
        record.kind = "newer".to_owned();
        world.record(record).await;

        let leftovers = world.take_down().await.unwrap();
        let [Leftover::Whole(Unremovable { reason, .. })] = leftovers.as_slice() else {
            panic!("{leftovers:?}");
        };
        assert_eq!(reason.to_string(), "this wtctl knows no kind `newer`");
        assert!(!world.has_environment().await);
    }

    #[tokio::test]
    async fn a_resource_that_is_recorded_meanwhile_is_removed_too() {
        // One of them has the name of a resource that was just removed.
        for resource in ["api.dev", "api.late"] {
            let world = World::new().await;
            world.set_up(two()).await.unwrap();
            world.take_log();
            let late = Event::Record(Box::new(world.record_of(resource)));
            world.meanwhile("drop", late);

            let leftovers = world.take_down().await.unwrap();
            assert_eq!(leftovers, []);
            let late = format!("remove {}", resource.replace('.', "_"));
            assert_eq!(
                world.take_log(),
                ["remove api_dev", "remove web_pg", late.as_str()]
            );
            assert!(!world.has_environment().await);
        }
    }

    #[tokio::test]
    async fn a_resource_that_was_left_behind_and_is_recorded_elsewhere_is_removed_there() {
        let world = World::new().await;
        world.set_up(two()).await.unwrap();
        world.take_log();
        world.fail(FakeStep::Remove, "api_dev");
        let mut elsewhere = world.record_of("api.dev");
        elsewhere.details["record"]["server"] = json!("other");
        world.meanwhile("drop", Event::Record(Box::new(elsewhere)));

        let leftovers = world.take_down().await.unwrap();
        let [leftover] = leftovers.try_into().unwrap();
        assert!(leftover.to_string().contains("_api_dev on local"));
        let log = ["remove api_dev", "remove web_pg", "remove api_dev"];
        assert_eq!(world.take_log(), log);
        assert!(!world.has_environment().await);
    }

    #[tokio::test]
    async fn an_attach_after_half_a_detach_creates_what_is_gone() {
        let world = World::new().await;
        world.set_up(two()).await.unwrap();
        world.use_by_the_app("local/api_dev");
        world.meanwhile("forget api.dev", Event::LoseAnswer);
        let leftovers = world.take_down().await.unwrap_err();
        // The part that stayed is known to nobody else.
        assert!(matches!(leftovers.as_slice(), [Leftover::Part { .. }]));
        assert_eq!(world.recorded().await, ["web.pg ready"]);
        world.take_log();

        world.set_up(two()).await.unwrap();
        assert_eq!(world.take_log(), ["plan api_dev", "create api_dev"]);
        assert_eq!(world.recorded().await, ["api.dev ready", "web.pg ready"]);
    }
}
