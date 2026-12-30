use std::path::{Path, PathBuf};

use wtctl_adapters::Adapters;
use wtctl_config::{Config, Parts, Problem, ReadError, Source};
use wtctl_model::SetName;

use super::error::Error;
use super::git::{self, Branch};
use crate::orchestrator::AdapterKinds;

/// The config that a command has to follow.
pub(super) struct InForce {
    pub(super) config: Config,
    /// The base branch, if the config was read from it.
    pub(super) branch: Option<Branch>,
}

impl InForce {
    /// The name of the namespace that a command works on when it is given none, in the worktree with
    /// this root. The current folder never chooses one, because the same command would then do
    /// different things.
    pub(super) fn default_namespace(&self, root: &Path) -> Result<&str, Error> {
        let Some((name, _)) = self.config.root_namespace() else {
            return Err(self.not_found(
                "the project has no root namespace, the one whose folder is `.`; choose one with \
                 `--namespace <name>`",
            ));
        };
        match self.app_around(root)? {
            Some(of_folder) => Err(Error::NamespaceRequired {
                of_folder: of_folder.to_owned(),
                root: name.clone(),
            }),
            None => Ok(name),
        }
    }

    /// The namespace, other than the root one, whose folder holds the current one. When one app is
    /// inside another, it is the inner one.
    fn app_around(&self, root: &Path) -> Result<Option<&str>, Error> {
        // The real folders are compared, because either can have been reached through a link.
        let current = Path::new(".").canonicalize();
        let current = current.map_err(|_| Error::NotInWorktree)?;
        let apps = self.config.namespaces.iter().filter(|(_, n)| n.path != ".");
        let around = apps.filter_map(|(name, namespace)| {
            let folder = root.join(&namespace.path).canonicalize().ok()?;
            let depth = folder.components().count();
            current.starts_with(folder).then_some((depth, name))
        });
        Ok(around.max().map(|(_, name)| name.as_str()))
    }

    /// The variables that a command in the worktree with this root works on when a person names
    /// these, or none.
    pub(super) fn set<'a>(
        &'a self,
        root: &Path,
        namespace: Option<&'a str>,
        variant: Option<&'a str>,
    ) -> Result<SetName<'a>, Error> {
        let namespace = match namespace {
            Some(namespace) => namespace,
            None => self.default_namespace(root)?,
        };
        let Some(content) = self.config.namespaces.get(namespace) else {
            return Err(self.no_such_namespace(namespace));
        };
        if let Some(variant) = variant
            && !content.variants.contains_key(variant)
        {
            let names: Vec<_> = content.variants.keys().map(String::as_str).collect();
            let names = if names.is_empty() {
                "none".to_owned()
            } else {
                names.join(", ")
            };
            return Err(Error::VariantNotFound(format!(
                "the namespace `{namespace}` has no variant `{variant}`; in {}, its variants are: \
                 {names}{}",
                self.config.file,
                self.other_config()
            )));
        }
        Ok(SetName { namespace, variant })
    }

    /// The error for a namespace that a person named and that is not there.
    pub(super) fn no_such_namespace(&self, name: &str) -> Error {
        self.not_found(&format!("there is no namespace `{name}`"))
    }

    fn not_found(&self, message: &str) -> Error {
        let names: Vec<_> = self.config.namespaces.keys().map(String::as_str).collect();
        Error::NamespaceNotFound(format!(
            "{message}; {} has: {}{}",
            self.config.file,
            names.join(", "),
            self.other_config()
        ))
    }

    /// What to do about something that is missing, when the config is not that of the
    /// worktree.
    fn other_config(&self) -> String {
        self.branch.as_ref().map_or_default(|branch| {
            format!(
                "; if only the config of this worktree has it, use that one with `wtctl attach \
                 --config <file>` until it is on the base branch `{}`",
                branch.name
            )
        })
    }
}

/// The config that is committed on the base branch, with that branch.
pub(super) struct Committed {
    pub(super) config: Config,
    pub(super) branch: Branch,
}

impl From<Committed> for InForce {
    fn from(Committed { config, branch }: Committed) -> Self {
        let branch = Some(branch);
        Self { config, branch }
    }
}

/// The kinds of resources that a config can declare.
pub(super) fn kinds() -> AdapterKinds {
    AdapterKinds(Adapters::built_in())
}

/// Finds the config that is in force for a worktree. `chosen` is the file that
/// the worktree was attached with, if it was attached with one.
pub(super) async fn in_force(root: &Path, chosen: Option<&Path>) -> Result<InForce, Error> {
    let from_disk = |config| InForce {
        config,
        branch: None,
    };
    if chosen.is_some() {
        return wtctl_config::read(root, chosen, &kinds())
            .map(from_disk)
            .map_err(|error| not_on_disk(error, chosen));
    }
    let branch = base_branch(root).await?;
    if let Some(found) = &branch
        && let Some(parts) = on_branch(found).await?
    {
        return match parts.finish(&kinds()) {
            Ok(config) => Ok(InForce { config, branch }),
            Err(error) => Err(not_on_disk(error, None)),
        };
    }
    // A new project works before its config is merged.
    wtctl_config::read(root, None, &kinds())
        .map(from_disk)
        .map_err(|error| match (&error, &branch) {
            (ReadError::NotFound(_), Some(Branch { name, .. })) => Error::ConfigNotFound(format!(
                "there is no config in {} or on the base branch `{name}`; {CREATE_ONE}",
                root.display()
            )),
            _ => not_on_disk(error, None),
        })
}

/// The config that every worktree follows that has not chosen another one.
pub(super) async fn committed(root: &Path) -> Result<Committed, Error> {
    let name = base_branch_name(root).await?;
    if let Some(branch) = git::find_branch(&name).await?
        && let Some(parts) = on_branch(&branch).await?
    {
        return match parts.finish(&kinds()) {
            Ok(config) => Ok(Committed { config, branch }),
            Err(error) => Err(not_on_disk(error, None)),
        };
    }
    Err(Error::ConfigNotFound(format!(
        "there is no config on the base branch `{name}`; create one with `wtctl init` if there is \
         none, and commit it there"
    )))
}

/// Fails when the worktree with this root, which has `branch` checked out, does not lead to the
/// base branch `expected`. Every later command there would look for the config elsewhere.
pub(super) async fn require_base_branch(
    root: &Path,
    branch: &str,
    expected: &Branch,
) -> Result<(), Error> {
    let found = base_branch(root).await?;
    if found.is_some_and(|found| found.name == expected.name) {
        return Ok(());
    }
    Err(Error::ConfigNotFound(format!(
        "the branch `{branch}` has no config that names the base branch `{}`, so wtctl would not \
         find the config of the project there; start from a branch that has it, or merge it into \
         this one",
        expected.name
    )))
}

/// The root config on the base branch, with what it includes. There is nothing
/// when that branch has none.
pub(super) async fn on_base_branch(root: &Path) -> Result<Option<Parts>, Error> {
    match base_branch(root).await? {
        Some(branch) => on_branch(&branch).await,
        None => Ok(None),
    }
}

/// The root config on the branch called `name`, as git calls the file. Whether
/// wtctl can use it does not matter.
pub(super) async fn file_on_branch(name: &str) -> Result<Option<String>, Error> {
    let Some(branch) = git::find_branch(name).await? else {
        return Ok(None);
    };
    let paths = wtctl_config::paths_in(".");
    let texts = git::files(&branch, &paths).await?;
    let found = paths.iter().find(|path| texts.contains_key(*path));
    Ok(found.map(|path| format!("{}:{path}", branch.name)))
}

const CREATE_ONE: &str = "run `wtctl init` to create one, or switch to a branch that has it";

/// `chosen` is the file that was read in place of the worktree's own config.
pub(super) fn not_on_disk(error: ReadError, chosen: Option<&Path>) -> Error {
    match error {
        ReadError::Invalid(problems) => invalid(problems),
        ReadError::NotFound(path) => Error::ConfigNotFound(if chosen.is_some() {
            format!(
                "there is no file {}, the config that this worktree was attached with; run \
                 `wtctl attach --default-config` to go back to the config of the project",
                path.display()
            )
        } else {
            format!("there is no config in {}; {CREATE_ONE}", path.display())
        }),
    }
}

/// Whoever forgot the prefix `shell.` is told so.
fn invalid(mut problems: Vec<Problem>) -> Error {
    for problem in &mut problems {
        if let Some(name) = &problem.missing_variable
            && std::env::var_os(name).is_some()
        {
            let advice = format!("; for the variable of the shell, write `${{shell.{name}}}`");
            problem.message.push_str(&advice);
        }
    }
    Error::ConfigInvalid(problems)
}

async fn base_branch(root: &Path) -> Result<Option<Branch>, Error> {
    git::find_branch(&base_branch_name(root).await?).await
}

/// The name of the base branch is in the config, which is on the base branch.
/// So the worktree's own config is asked for the name, and for nothing else.
async fn base_branch_name(root: &Path) -> Result<String, Error> {
    let name = wtctl_config::base_branch(root, &kinds());
    let name = name.map_err(|error| not_on_disk(error, None))?;
    Ok(match name {
        Some(name) => name,
        None => git::default_branch()
            .await?
            .unwrap_or_else(|| git::USUAL_BRANCH.to_owned()),
    })
}

async fn on_branch(branch: &Branch) -> Result<Option<Parts>, Error> {
    let root = wtctl_config::paths_in(".");
    let mut texts = git::files(branch, &root).await?;
    let found_in = |folder: &str, texts: &mut git::Texts| {
        let paths = wtctl_config::paths_in(folder).into_iter();
        paths
            .filter_map(|path| {
                let text = texts.remove(&path)?;
                let file = format!("{}:{path}", branch.name);
                Some(Source { file, text })
            })
            .collect::<Vec<_>>()
    };
    let Some(mut parts) = Parts::new(found_in(".", &mut texts)) else {
        return Ok(None);
    };
    let paths: Vec<_> = parts
        .folders()
        .iter()
        .flat_map(|folder| wtctl_config::paths_in(folder))
        .collect();
    let mut texts = git::files(branch, &paths).await?;
    parts.include(|folder| Ok(found_in(folder, &mut texts)));
    Ok(Some(parts))
}

/// Checks a file that a person named as the config of a worktree, and returns
/// its path. In the worktree, that starts with `root` whatever links the person
/// went through.
pub(super) fn choose(root: &Path, file: &Path) -> Result<PathBuf, Error> {
    let missing = || Error::ConfigNotFound(format!("there is no file {}", file.display()));
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(missing());
    };
    let folder = Path::new(".").join(folder);
    let path = folder.canonicalize().map_err(|_| missing())?.join(name);
    if !path.is_file() {
        return Err(missing());
    }
    let path = match root.canonicalize().map(|root| path.strip_prefix(root)) {
        Ok(Ok(inside)) => root.join(inside),
        _ => path,
    };
    match wtctl_config::read(root, Some(&path), &kinds()) {
        Ok(_) => Ok(path),
        Err(ReadError::Invalid(problems)) => Err(invalid(problems)),
        Err(ReadError::NotFound(_)) => Err(missing()),
    }
}
