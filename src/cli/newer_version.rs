use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Serialize, Serializer};
use wtctl_model::Release;
use wtctl_platform::Directories;

use super::env::quoted;
use crate::orchestrator::{NewestRelease, is_version_check_on};

/// A release that came after this wtctl.
pub(super) struct NewerVersion {
    version: Release,
    /// Where this wtctl is, when the install script would put the new one elsewhere.
    folder: Option<PathBuf>,
}

impl NewerVersion {
    /// What the server has found out. Nothing that goes wrong here matters to a command.
    pub(super) fn find(directories: &Directories) -> Option<Self> {
        let NewestRelease { version, .. } = NewestRelease::read(directories)?;
        if !version.is_newer_than(env!("CARGO_PKG_VERSION")) || !is_version_check_on() {
            return None;
        }
        let program = real(std::env::current_exe().ok()?);
        let folder = program.parent().map(Path::to_owned);
        let usual = wtctl_platform::home().map(|home| real(home.join(".local/bin")));
        Some(Self {
            version,
            folder: folder.filter(|folder| usual.as_ref() != Some(folder)),
        })
    }
}

/// The path without links, if it can be found out.
fn real(path: PathBuf) -> PathBuf {
    fs::canonicalize(&path).unwrap_or(path)
}

impl Serialize for NewerVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.version.serialize(serializer)
    }
}

impl fmt::Display for NewerVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "wtctl {} is available, and this is {}.\n\
             Whether to upgrade is for the user to decide:\n  \
             curl -fsSL https://wtctl.dev/install.sh | ",
            self.version,
            env!("CARGO_PKG_VERSION"),
        )?;
        if let Some(folder) = &self.folder {
            let folder = quoted(&folder.display().to_string());
            write!(f, "WTCTL_INSTALL_DIR={folder} ")?;
        }
        f.write_str("sh")
    }
}
