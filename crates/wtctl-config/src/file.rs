//! What the file of a config is called.

use std::path::{Path, PathBuf};

/// The name `create` gives the config.
pub const NAME: &str = "wtctl.yaml";

/// Every name a config can have.
const NAMES: [&str; 3] = [NAME, "wtctl.yml", "wtctl.toml"];

/// Finds the config in a folder.
#[must_use]
pub fn find(folder: &Path) -> Option<PathBuf> {
    find_all(folder).next()
}

pub(crate) fn find_all(folder: &Path) -> impl Iterator<Item = PathBuf> {
    NAMES
        .iter()
        .map(|name| folder.join(name))
        // Unlike `exists`, this also finds a link that leads nowhere.
        .filter(|path| path.symlink_metadata().is_ok())
}

/// The paths that a config in `folder` can have. They have `/` between the parts
/// on every system, as `folder` has.
#[must_use]
pub fn paths_in(folder: &str) -> [String; 3] {
    NAMES.map(|name| {
        if folder == "." {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        }
    })
}
