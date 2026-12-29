//! Creates, stops, starts and removes what an environment owns outside of wtctl, such as a database.
//!
//! The adapters know how, and the server keeps the records. This module decides what
//! happens to which resource and in which order. It never asks which adapter it has.

mod declared;
mod details;
mod folders;
mod given;
mod hash;
mod order;
mod outcome;
mod records;
mod renew;
mod set_up;
mod suspend;
mod take_down;
#[cfg(test)]
pub(super) mod testing;

use std::collections::{BTreeMap, BTreeSet};

use wtctl_adapters::{Adapters, Failure};
use wtctl_model::{Outputs, ResourceName, StoredResource};

pub(crate) use declared::{Declared, Fragment, Named};
use details::Details;
pub(crate) use folders::Folders;
pub(crate) use outcome::{
    Action, Cause, Leftover, NotSetUp, Outcome, Reason, Removed, Report, Unremovable,
};
pub(crate) use records::{Records, SuspensionRecords};
pub(crate) use set_up::Prepared;
pub(crate) use suspend::{NotStopped, NotSuspended, Resumed, StoppedResource, Suspended};

/// The resources of one environment.
pub(crate) struct Resources<R> {
    pub(crate) adapters: Adapters,
    pub(crate) records: R,
}

impl<R: Records> Resources<R> {
    /// What each resource gives that the environment has, whether or not it is ready. It
    /// contacts none of them.
    pub(crate) async fn outputs(
        &self,
    ) -> Result<BTreeMap<ResourceName, Result<Outputs, Failure>>, R::Error> {
        let stored = self.records.read().await?.into_iter();
        let outputs = stored.map(|stored| {
            let outputs = given::outputs(&self.adapters, &stored);
            (stored.record.name, outputs)
        });
        Ok(outputs.collect())
    }
}

impl<R> Resources<R> {
    /// Removes the resource like `remove`, while all of `going` are removed too. One that cannot
    /// be removed goes with the one that it is inside of, such as a database whose server has
    /// stopped. When that one cannot be removed either, this is said of that one alone.
    async fn remove_among(
        &self,
        stored: &StoredResource,
        going: &[&StoredResource],
    ) -> Result<Vec<Leftover>, Unremovable> {
        match self.remove(stored).await {
            Err(_) if self.host_among(stored, going).is_some() => Ok(Vec::new()),
            removed => removed,
        }
    }

    /// The one of the `others` that the resource is inside of and that wtctl runs, such as a server
    /// in a container for a database. Another database can also say where the server is, and then
    /// that one tells what this one is in.
    fn host_among<'a>(
        &self,
        stored: &'a StoredResource,
        others: &[&'a StoredResource],
    ) -> Option<&'a ResourceName> {
        // Records of different times could form a circle.
        let mut seen = BTreeSet::new();
        let mut next = vec![stored];
        while let Some(stored) = next.pop() {
            // One that nobody can read is in nothing that is known.
            let Ok(details) = Details::read(&stored.record) else {
                continue;
            };
            let hosts = others.iter().copied();
            for host in hosts.filter(|other| details.hosts().contains(&other.record.name)) {
                if self.adapters.can_stop(&host.record.kind) {
                    return Some(&host.record.name);
                }
                if seen.insert(&host.record.name) {
                    next.push(host);
                }
            }
        }
        None
    }

    /// Removes the resource, and leaves its record alone. What has to stay of it is
    /// returned.
    async fn remove(&self, stored: &StoredResource) -> Result<Vec<Leftover>, Unremovable> {
        let removed = async {
            let details = Details::read(&stored.record)?;
            let values = details.values(stored);
            let kind = &stored.record.kind;
            self.adapters.remove(kind, &details.record, &values).await
        };
        match removed.await {
            Ok(parts) => {
                let parts = parts.into_iter().map(|part| Leftover::Part {
                    resource: stored.record.name.clone(),
                    part,
                });
                Ok(parts.collect())
            }
            Err(reason) => Err(self.unremovable(stored, reason)),
        }
    }

    fn unremovable(&self, stored: &StoredResource, reason: Failure) -> Unremovable {
        let record = &stored.record;
        let description = match Details::read(record) {
            Ok(details) => self.adapters.describe(&record.kind, &details.record),
            Err(_) => self.adapters.describe(&record.kind, &record.details),
        };
        Unremovable {
            resource: record.name.clone(),
            description,
            reason,
        }
    }
}
