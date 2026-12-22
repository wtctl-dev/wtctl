//! Writes the env files that the config names, and reports on them.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use wtctl_config::Config;
use wtctl_model::{InUse, SetName, VariableName};

use super::error::Error;
use super::output::{self, Warning};
use super::{client, env, git};
use crate::orchestrator::{self, EnvFileContent, EnvFileWritten, Missing, NotWritten, Resolved};

/// A file that holds the variables of a namespace or of a variant now.
#[derive(Debug, Serialize)]
pub(super) struct EnvFile {
    /// It starts at the root of the worktree.
    path: String,
    namespace: String,
    variant: Option<String>,
    action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Written,
    Kept,
}

/// A variable that is not in the files of its namespace or variant.
pub(super) enum LeftOut {
    NoValue {
        variable: VariableName,
        reason: Missing,
    },
    /// No way to write the value is read in the same way by every tool.
    NoForm {
        variable: VariableName,
        files: Vec<PathBuf>,
    },
}

/// What came of writing the files.
#[derive(Default)]
pub(super) struct EnvFiles {
    /// They are sorted by path.
    pub(super) files: Vec<EnvFile>,
    pub(super) left_out: Vec<LeftOut>,
}

/// Writes the files of every namespace and variant whose app the worktree has. The resources of the
/// environment have to be ready.
pub(super) async fn write(
    root: &Path,
    config: &Config,
    environment: &str,
) -> Result<EnvFiles, Error> {
    let sets = config.sets();
    let sets: Vec<_> = sets
        .filter(|set| !set.env_files.is_empty() && has_app(&root.join(set.path)))
        .collect();
    if sets.is_empty() {
        return Ok(EnvFiles::default());
    }
    let wanted = orchestrator::wanted_values(config);
    let generated = client::make_values(environment.to_owned(), wanted, InUse::Keep, None);
    let Some(generated) = generated.await? else {
        return Err(Error::NotAttached {
            worktree: root.to_owned(),
        });
    };

    let mut left_out = Vec::new();
    let mut names = Vec::new();
    let mut texts = Vec::new();
    for set in sets {
        let resolved = env::resolve(config, environment, set.name, generated.clone()).await?;
        let mut values = Vec::new();
        for (name, resolved) in resolved {
            match resolved {
                Resolved::Value(value) => values.push((name, value)),
                Resolved::Missing(reason) => left_out.push(LeftOut::NoValue {
                    variable: set.name.variable(&name),
                    reason,
                }),
            }
        }
        let values = values.iter().map(|(n, v)| (n.as_str(), v.as_str()));
        let content = EnvFileContent::of(values);
        let files = set.env_files.iter();
        let files: Vec<_> = files.map(|f| f.from_root(set.path)).collect();
        left_out.extend(content.left_out.into_iter().map(|name| LeftOut::NoForm {
            variable: set.name.variable(&name),
            files: files.clone(),
        }));
        for file in files {
            names.push((file.display().to_string(), set.name));
            texts.push((file, content.text.clone()));
        }
    }

    let written = orchestrator::write_env_files(root.to_owned(), texts).await?;
    let files = names.into_iter().zip(written);
    let mut files: Vec<_> = files
        .map(|((path, set), written)| EnvFile {
            path,
            namespace: set.namespace.to_owned(),
            variant: set.variant.map(ToOwned::to_owned),
            action: written.into(),
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(EnvFiles { files, left_out })
}

/// Whether there is an app in the folder. A branch need not have every app of the config, and git
/// leaves an empty folder for a submodule that was not fetched. It could not be fetched any more
/// if a file were there.
fn has_app(folder: &Path) -> bool {
    let is_empty = fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none());
    folder.is_dir() && !is_empty
}

/// A warning for each file that a commit could take with it.
pub(super) async fn not_ignored(root: &Path, files: &[EnvFile]) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    for EnvFile { path, .. } in files {
        if !git::is_ignored(&root.join(path)).await? {
            warnings.push(Warning {
                name: path.clone(),
                message: format!(
                    "git does not ignore {path}, which can hold secrets that a commit would take \
                     with it; add it to `.gitignore`, and run `git rm --cached` if git tracks it"
                ),
            });
        }
    }
    Ok(warnings)
}

impl LeftOut {
    /// Whether a value of the vault is the reason.
    pub(super) fn is_missing_in_vault(&self) -> bool {
        match self {
            Self::NoValue { reason, .. } => matches!(reason, Missing::Vault(_)),
            Self::NoForm { .. } => false,
        }
    }
}

impl From<&LeftOut> for Warning {
    fn from(left_out: &LeftOut) -> Self {
        match left_out {
            LeftOut::NoValue { variable, reason } => Self {
                name: variable.to_string(),
                message: env::not_set(variable, reason),
            },
            LeftOut::NoForm { variable, files } => {
                let files: Vec<_> = files.iter().map(|f| f.display().to_string()).collect();
                Self {
                    name: variable.to_string(),
                    message: format!(
                        "{variable} is not in {}, because the tools that read such files do not \
                         agree on how to write its value; `wtctl exec` gives it to a program",
                        files.join(" and ")
                    ),
                }
            }
        }
    }
}

impl From<EnvFileWritten> for Action {
    fn from(written: EnvFileWritten) -> Self {
        match written {
            EnvFileWritten::Written => Self::Written,
            EnvFileWritten::Kept => Self::Kept,
        }
    }
}

impl From<NotWritten> for Error {
    fn from(NotWritten { path, source }: NotWritten) -> Self {
        Self::EnvironmentFileFailed {
            action: "write",
            path,
            source,
        }
    }
}

impl EnvFile {
    pub(super) fn is_kept(&self) -> bool {
        self.action == Action::Kept
    }
}

impl fmt::Display for EnvFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            path,
            namespace,
            variant,
            action,
        } = self;
        let path = output::in_one_line(path);
        let variant = variant.as_deref();
        let set = SetName { namespace, variant };
        match action {
            Action::Written => write!(f, "wrote the variables of {set} to {path}"),
            Action::Kept => write!(f, "kept {path}, which has the variables of {set}"),
        }
    }
}
