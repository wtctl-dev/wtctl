//! What the tests of several modules need.

use std::path::Path;

use crate::{Files, Registry};

/// Opens the registry in `folder`, or creates it.
pub(crate) async fn open(folder: &Path) -> Registry {
    let files = Files {
        database: folder.join("wtctl.db"),
        key: folder.join("vault.key"),
    };
    Registry::open(files).await.unwrap()
}
