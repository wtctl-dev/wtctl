use std::ffi::OsString;
use std::fs::{self, DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::ClaimError;

/// Where wtctl keeps its files. The rule is the same on Linux and macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directories {
    pub(crate) state: PathBuf,
    pub(crate) runtime: PathBuf,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("there is nowhere to keep wtctl's files: set HOME or XDG_STATE_HOME to an absolute path")]
pub struct NoDirectories;

impl Directories {
    pub fn from_env() -> Result<Self, NoDirectories> {
        Self::resolve(
            std::env::var_os("XDG_STATE_HOME"),
            std::env::var_os("XDG_RUNTIME_DIR"),
            std::env::var_os("HOME"),
        )
    }

    /// The directories of a shell that sets `HOME` alone. They are the same for
    /// every shell of a user.
    pub fn from_home() -> Result<Self, NoDirectories> {
        Self::resolve(None, None, std::env::var_os("HOME"))
    }

    /// The directories of a shell with these values for `XDG_STATE_HOME` and
    /// `XDG_RUNTIME_DIR`.
    pub(crate) fn from_variables(state_home: &str, runtime_dir: &str) -> Option<Self> {
        let [state, runtime] = [state_home, runtime_dir]
            .map(|value| absolute(Some(value.into())).map(|path| path.join("wtctl")));
        Some(Self {
            state: state?,
            runtime: runtime?,
        })
    }

    /// The variables that lead another wtctl to these directories.
    #[must_use]
    pub fn variables(&self) -> [(&'static str, &Path); 2] {
        // Both end with the `wtctl` that was added to the value.
        let parent = |path| Path::parent(path).unwrap_or(path);
        [
            ("XDG_STATE_HOME", parent(&self.state)),
            ("XDG_RUNTIME_DIR", parent(&self.runtime)),
        ]
    }

    fn resolve(
        state_home: Option<OsString>,
        runtime_dir: Option<OsString>,
        home: Option<OsString>,
    ) -> Result<Self, NoDirectories> {
        let state = absolute(state_home)
            .or_else(|| absolute(home).map(|home| home.join(".local/state")))
            .ok_or(NoDirectories)?
            .join("wtctl");
        let runtime = absolute(runtime_dir).map_or_else(|| state.clone(), |dir| dir.join("wtctl"));
        Ok(Self { state, runtime })
    }

    #[must_use]
    pub fn state(&self) -> &Path {
        &self.state
    }

    #[must_use]
    pub fn socket(&self) -> PathBuf {
        self.runtime.join("server.sock")
    }

    /// The log of a server that runs apart from any terminal.
    #[must_use]
    pub fn log(&self) -> PathBuf {
        self.state.join("server.log")
    }

    #[must_use]
    pub fn database(&self) -> PathBuf {
        self.state.join("wtctl.db")
    }

    /// What the server knows of the newest release of wtctl.
    #[must_use]
    pub fn newest_release(&self) -> PathBuf {
        self.state.join("newest-release.json")
    }

    /// The key that the secret values in the database are encrypted with.
    #[must_use]
    pub fn key(&self) -> PathBuf {
        self.state.join("vault.key")
    }
}

/// The folder for settings that this shell names, if it does.
pub(crate) fn config_home() -> Option<PathBuf> {
    absolute(std::env::var_os("XDG_CONFIG_HOME"))
}

/// The home folder of the user, if it is known.
#[must_use]
pub fn home() -> Option<PathBuf> {
    absolute(std::env::var_os("HOME"))
}

/// The file with the user's own settings, whether or not it is there. The rule is the same on
/// Linux and macOS. There is nothing when no folder for it is known.
#[must_use]
pub fn user_settings() -> Option<PathBuf> {
    user_settings_in(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

fn user_settings_in(config_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let folder = absolute(config_home).or_else(|| absolute(home).map(|home| home.join(".config")));
    folder.map(|folder| folder.join("wtctl/settings.yaml"))
}

/// A variable that does not hold an absolute path counts as unset.
pub(crate) fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

/// Makes sure that `path` is a directory only this user can enter.
pub(crate) fn create_private(path: &Path) -> Result<(), ClaimError> {
    let failed = |source: io::Error| ClaimError::Create {
        path: path.to_owned(),
        source,
    };

    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(failed)?;

    // The directory may have been there already, with another owner or mode.
    let owner = fs::metadata(path).map_err(failed)?.uid();
    if owner != rustix::process::geteuid().as_raw() {
        return Err(ClaimError::NotOwned {
            path: path.to_owned(),
        });
    }
    fs::set_permissions(path, Permissions::from_mode(0o700)).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(state: &str, runtime: &str, home: &str) -> Result<Directories, NoDirectories> {
        let set = |value: &str| (value != "unset").then(|| OsString::from(value));
        Directories::resolve(set(state), set(runtime), set(home))
    }

    fn at(state: &str, runtime: &str) -> Directories {
        Directories {
            state: state.into(),
            runtime: runtime.into(),
        }
    }

    #[test]
    fn each_variable_is_used_when_set() {
        assert_eq!(
            resolve("/data/state", "/run/user/1000", "/home/ada"),
            Ok(at("/data/state/wtctl", "/run/user/1000/wtctl"))
        );
        assert_eq!(
            resolve("/data/state", "unset", "/home/ada"),
            Ok(at("/data/state/wtctl", "/data/state/wtctl"))
        );
        let default = "/home/ada/.local/state/wtctl";
        assert_eq!(
            resolve("unset", "unset", "/home/ada"),
            Ok(at(default, default))
        );
    }

    #[test]
    fn a_relative_or_empty_path_counts_as_unset() {
        let default = "/home/ada/.local/state/wtctl";
        assert_eq!(
            resolve("state", "run", "/home/ada"),
            Ok(at(default, default))
        );
        assert_eq!(
            resolve("", "/run/user/1000", "/home/ada"),
            Ok(at(default, "/run/user/1000/wtctl"))
        );
    }

    #[test]
    fn the_settings_of_the_user_are_in_the_folder_for_settings() {
        let default = Some("/home/ada/.config/wtctl/settings.yaml");
        for (config_home, home, expected) in [
            (
                Some("/data/config"),
                Some("/home/ada"),
                Some("/data/config/wtctl/settings.yaml"),
            ),
            (None, Some("/home/ada"), default),
            (Some("config"), Some("/home/ada"), default),
            (None, None, None),
        ] {
            let file = user_settings_in(config_home.map(Into::into), home.map(Into::into));
            assert_eq!(file.as_deref(), expected.map(Path::new));
        }
    }

    #[test]
    fn there_is_no_answer_without_a_state_directory() {
        assert_eq!(
            resolve("unset", "/run/user/1000", "unset"),
            Err(NoDirectories)
        );
        assert_eq!(
            resolve("unset", "/run/user/1000", "ada"),
            Err(NoDirectories)
        );
    }
}
