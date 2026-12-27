use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use wtctl_adapters::Failure;
use wtctl_config::Config;
use wtctl_model::ResourceName;

/// The folder of each namespace of the config in the worktree, as an absolute path.
pub(crate) struct Folders(BTreeMap<String, PathBuf>);

impl Folders {
    pub(crate) fn new(worktree: &Path, config: &Config) -> Self {
        let namespaces = config.namespaces.iter();
        let folders = namespaces.map(|(name, namespace)| {
            // Without the `.` that stands for the root.
            let folder = worktree.join(&namespace.path).components().collect();
            (name.clone(), folder)
        });
        Self(folders.collect())
    }

    /// The one that the resource belongs to.
    pub(in crate::orchestrator) fn of(&self, resource: &ResourceName) -> Result<&Path, Failure> {
        let folder = self.0.get(&resource.namespace).map(PathBuf::as_path);
        folder.ok_or_else(|| {
            let namespace = &resource.namespace;
            Failure::new(format!("the config has no namespace `{namespace}`"))
        })
    }
}
