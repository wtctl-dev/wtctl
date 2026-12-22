use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::name::working_folder;

/// A file that the variables of a namespace are written into. Its path starts at the folder of
/// the namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvFile(String);

/// Why a text is no path of an env file.
#[derive(Debug, thiserror::Error)]
pub enum EnvFileError {
    #[error("it is empty; give the path of a file, such as `.env`")]
    Empty,
    #[error("`{0}` is absolute; write it relative to the folder of the namespace")]
    Absolute(String),
    #[error("`{0}` is the folder of the namespace; give the path of a file in it, such as `.env`")]
    Folder(String),
    #[error("`{0}` holds `..`, but a namespace can only write files in its own folder")]
    Above(String),
    #[error("`{path}` is in `{folder}`, which is not for env files; choose another path")]
    Kept { path: String, folder: &'static str },
    #[error("it holds a line break, but each file is an entry of its own")]
    LineBreak,
    #[error("it holds a NUL character, which no path can")]
    Nul,
}

impl FromStr for EnvFile {
    type Err = EnvFileError;

    fn from_str(written: &str) -> Result<Self, EnvFileError> {
        if written.contains(['\n', '\r']) {
            return Err(EnvFileError::LineBreak);
        }
        if written.contains('\0') {
            return Err(EnvFileError::Nul);
        }
        if written.is_empty() {
            return Err(EnvFileError::Empty);
        }
        if written.starts_with('/') {
            return Err(EnvFileError::Absolute(written.to_owned()));
        }
        let parts: Vec<_> = written
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .collect();
        if parts.is_empty() {
            return Err(EnvFileError::Folder(written.to_owned()));
        }
        if parts.contains(&"..") {
            return Err(EnvFileError::Above(written.to_owned()));
        }
        if let Some(folder) = working_folder(&parts) {
            return Err(EnvFileError::Kept {
                path: written.to_owned(),
                folder,
            });
        }
        Ok(Self(parts.join("/")))
    }
}

impl EnvFile {
    /// Its path from the root of the worktree. `folder` is the folder of the namespace.
    #[must_use]
    pub fn from_root(&self, folder: &str) -> PathBuf {
        if folder == "." {
            PathBuf::from(&self.0)
        } else {
            Path::new(folder).join(&self.0)
        }
    }
}
