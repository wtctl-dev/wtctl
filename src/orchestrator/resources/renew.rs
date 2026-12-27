use std::collections::BTreeMap;

use wtctl_model::ResourceName;

use super::given::Given;
use super::order::sorted;
use super::set_up::not_finished;
use super::{Declared, Folders, Leftover, NotSetUp, Records, Resources};

impl<R: Records> Resources<R> {
    /// Gives the `marked` resources the values that were made for them, each after those it
    /// uses. `declared` are those of them whose secrets are filled in from the config again.
    /// The others keep the secrets that are stored. When it is cut short, the next `attach`
    /// goes on from there. What stays of a resource whose environment is gone is added to
    /// `leftovers`.
    pub(in crate::orchestrator) async fn renew(
        &self,
        declared: Vec<Declared>,
        marked: &[ResourceName],
        folders: &Folders,
        leftovers: &mut Vec<Leftover>,
    ) -> Result<(), NotSetUp<R::Error>> {
        let declared = declared.into_iter();
        let mut declared: BTreeMap<_, _> = declared.map(|d| (d.name.clone(), d)).collect();
        let recorded = self.records.read().await.map_err(NotSetUp::Records)?;
        let mut given = Given::new(&self.adapters);
        for mut stored in sorted(recorded) {
            if marked.contains(&stored.record.name) {
                if let Some(declared) = declared.remove(&stored.record.name) {
                    let secrets = declared.secrets_when_kept(stored.state, &given);
                    let secrets = secrets.map_err(not_finished(&stored))?;
                    let settings = declared.settings_hash();
                    self.update(&mut stored, settings, secrets).await?;
                }
                self.finish(&stored, folders, leftovers).await?;
            }
            given.add(stored);
        }
        Ok(())
    }
}
