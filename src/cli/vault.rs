use std::fmt;
use std::io::{self, IsTerminal, Read};

use serde::Serialize;
use tokio::task::block_in_place;
use wtctl_config::Config;
use wtctl_model::{VaultName, VaultScope, VaultSource, VaultValue};
use wtctl_platform::{AskError, HiddenInput};

use super::error::Error;
use super::folder::Claim;
use super::table::table;
use super::{client, config, folder, git, state};
use crate::orchestrator::{self, NoVaultValue, Standing, State};

/// Whose values a command works on.
#[derive(Serialize)]
struct Owner {
    project: String,
    /// Without one, they are those of the project.
    environment: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Set {
    #[serde(flatten)]
    owner: Owner,
    stored: Vec<VaultName>,
    /// Those that were asked for and that nobody gave.
    #[serde(skip)]
    skipped: Vec<VaultName>,
    /// The config names files that a value can be in.
    #[serde(skip)]
    has_env_files: bool,
}

#[derive(Serialize)]
pub(super) struct List {
    project: String,
    values: Vec<Standing>,
}

#[derive(Serialize)]
pub(super) struct Remove {
    #[serde(flatten)]
    owner: Owner,
    name: VaultName,
    removed: bool,
}

impl Owner {
    /// The project of the current worktree, or its environment, which it must have
    /// then. The config is the one that this worktree uses.
    async fn find(is_environment: bool) -> Result<(Self, Config), Error> {
        if !is_environment {
            let config = in_force().await?.config;
            return Ok((Self::new(&config, None), config));
        }
        let root = git::root().await?;
        let (environment, chosen) = state::State::of(&root).await?.attached(&root)?;
        let config = config::in_force(&root, chosen.as_deref()).await?.config;
        Ok((Self::new(&config, Some(environment)), config))
    }

    fn new(config: &Config, environment: Option<String>) -> Self {
        Self {
            project: config.project.to_string(),
            environment,
        }
    }

    fn scope(&self) -> VaultScope {
        match &self.environment {
            Some(environment) => VaultScope::Environment {
                id: environment.clone(),
                project: self.project.clone(),
            },
            None => VaultScope::Project(self.project.clone()),
        }
    }

    /// The command that stores the value `name` for the same owner.
    fn command(&self, name: &VaultName) -> String {
        let flag = match self.environment {
            Some(_) => " --environment",
            None => "",
        };
        format!("wtctl vault set {name}{flag}")
    }

    async fn store(&self, name: &VaultName, value: Vec<u8>) -> Result<(), Error> {
        let value = VaultValue::try_from(value).map_err(|error| Error::VaultValueInvalid {
            name: name.clone(),
            reason: error.to_string(),
        })?;
        client::set_vault_value(self.scope(), name.clone(), value).await
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.environment {
            Some(environment) => write!(f, "environment {environment}"),
            None => write!(f, "project {}", self.project),
        }
    }
}

/// Stores one value for the environment or for the project. Without a name, which the
/// command line allows only for the project, it stores every one that is missing.
pub(super) async fn set(name: Option<VaultName>, is_environment: bool) -> Result<Set, Error> {
    let Some(name) = name else {
        return set_missing().await;
    };
    let (owner, config) = Owner::find(is_environment).await?;
    let typed = if io::stdin().is_terminal() {
        let mut terminal = open_terminal()?;
        ask(&mut terminal, &owner, &name, "")?
    } else {
        block_in_place(read_input).map_err(|error| Error::VaultValueInvalid {
            name: name.clone(),
            reason: format!("standard input cannot be read: {error}"),
        })?
    };
    owner.store(&name, typed).await?;
    Ok(Set {
        owner,
        stored: vec![name],
        skipped: Vec::new(),
        has_env_files: has_env_files(&config),
    })
}

/// Each value is stored as soon as it is typed, so that whoever stops halfway keeps
/// what there is.
async fn set_missing() -> Result<Set, Error> {
    let config = in_force().await?.config;
    // What the environment of this worktree has does not count, because the values
    // are stored for the project.
    let owner = Owner::new(&config, None);
    let missing = gaps(&standings(&config, &owner).await?);
    let mut set = Set {
        owner,
        stored: Vec::new(),
        skipped: Vec::new(),
        has_env_files: has_env_files(&config),
    };
    let Some(first) = missing.first() else {
        return Ok(set);
    };
    if !io::stdin().is_terminal() {
        return Err(Error::NoTerminal(format!(
            "there is no terminal to ask for the values that the vault does not have: {}; run \
             `wtctl vault set` in a terminal, or store each of them from standard input, as in \
             `<command> | wtctl vault set {}`",
            list(missing.iter().map(NoVaultValue::name)),
            first.name(),
        )));
    }

    let mut terminal = open_terminal()?;
    for missing in &missing {
        let name = missing.name();
        let typed = ask(&mut terminal, &set.owner, name, ", or nothing to skip it")?;
        if typed.is_empty() {
            set.skipped.push(name.clone());
        } else {
            set.owner.store(name, typed).await?;
            set.stored.push(name.clone());
        }
    }
    Ok(set)
}

pub(super) async fn list_values() -> Result<List, Error> {
    let InForce { claim, config } = in_force().await?;
    // The server need not know the environment. Then the values are those of the
    // project.
    let environment = match claim {
        Claim::Environment { id, .. } => Some(id),
        Claim::NoEnvironment | Claim::Copied => None,
    };
    let owner = Owner::new(&config, environment);
    Ok(List {
        values: standings(&config, &owner).await?,
        project: owner.project,
    })
}

pub(super) async fn remove(name: VaultName, is_environment: bool) -> Result<Remove, Error> {
    let (owner, _) = Owner::find(is_environment).await?;
    let removed = client::remove_vault_value(owner.scope(), name.clone()).await?;
    Ok(Remove {
        owner,
        name,
        removed,
    })
}

/// The values that the config refers to and does not get, sorted by name. Those of
/// `environment` count, if there is one. It needs a server only if the config refers
/// to any.
pub(super) async fn missing(
    config: &Config,
    environment: Option<&str>,
) -> Result<Vec<NoVaultValue>, Error> {
    let refers_to_vault = !orchestrator::standings(config, Vec::new()).is_empty();
    Ok(if refers_to_vault {
        let owner = Owner::new(config, environment.map(str::to_owned));
        gaps(&standings(config, &owner).await?)
    } else {
        Vec::new()
    })
}

fn has_env_files(config: &Config) -> bool {
    let mut namespaces = config.namespaces.values();
    namespaces.any(|namespace| !namespace.env_files.is_empty())
}

fn gaps(standings: &[Standing]) -> Vec<NoVaultValue> {
    standings.iter().filter_map(Standing::gap).collect()
}

async fn standings(config: &Config, owner: &Owner) -> Result<Vec<Standing>, Error> {
    let listed = client::list_vault_values(owner.scope()).await?;
    Ok(orchestrator::standings(config, listed))
}

/// What the current worktree says of itself, and the config that it uses. It does not
/// have to be attached.
struct InForce {
    claim: Claim,
    config: Config,
}

async fn in_force() -> Result<InForce, Error> {
    let root = git::root().await?;
    let claim = folder::read(&root)?;
    let config = config::in_force(&root, claim.config()).await?.config;
    Ok(InForce { claim, config })
}

/// Reads all of standard input, and leaves out a line break at its end.
fn read_input() -> io::Result<Vec<u8>> {
    // Enough to see that a value is too long, whatever its end is. What comes after
    // that does not matter, and may never end.
    let limit = VaultValue::LONGEST + "\r\n".len() + 1;
    let mut input = Vec::new();
    io::stdin().take(limit as u64).read_to_end(&mut input)?;
    if input.ends_with(b"\n") {
        input.pop();
        if input.ends_with(b"\r") {
            input.pop();
        }
    }
    Ok(input)
}

fn open_terminal() -> Result<HiddenInput, Error> {
    HiddenInput::open().map_err(|error| no_answer(&error))
}

fn ask(
    terminal: &mut HiddenInput,
    owner: &Owner,
    name: &VaultName,
    hint: &str,
) -> Result<Vec<u8>, Error> {
    let question = format!("value for {name}{hint}: ");
    block_in_place(|| terminal.ask(&question)).map_err(|error| match error {
        AskError::Terminal(error) => no_answer(&error),
        AskError::SeveralLines | AskError::ControlCharacter => Error::VaultValueInvalid {
            name: name.clone(),
            reason: format!(
                "{error}; give such a value on standard input, as in `<command> | {}`",
                owner.command(name)
            ),
        },
    })
}

fn no_answer(error: &io::Error) -> Error {
    Error::NoTerminal(format!("cannot ask for a value on the terminal: {error}"))
}

fn list<'a>(names: impl IntoIterator<Item = &'a VaultName>) -> String {
    let names: Vec<_> = names.into_iter().map(VaultName::as_str).collect();
    names.join(", ")
}

impl fmt::Display for Set {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            owner,
            stored,
            skipped,
            has_env_files,
        } = self;
        match (stored.is_empty(), skipped.is_empty()) {
            (true, true) => write!(
                f,
                "nothing is missing: the vault has every value that the config of {owner} refers \
                 to"
            ),
            (true, false) => write!(f, "stored nothing; still missing: {}", list(skipped)),
            (false, true) => write!(f, "stored for {owner}: {}", list(stored)),
            (false, false) => write!(
                f,
                "stored for {owner}: {}\nstill missing: {}",
                list(stored),
                list(skipped)
            ),
        }?;
        if *has_env_files && !stored.is_empty() {
            f.write_str("\n`wtctl attach` writes what is stored into the env files of a worktree")?;
        }
        Ok(())
    }
}

impl fmt::Display for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { project, values } = self;
        if values.is_empty() {
            return write!(
                f,
                "the vault has no value for project {project}, and the config refers to none"
            );
        }
        let mut rows =
            vec![["", "NAME", "STATE", "SOURCE", "USED BY THE CONFIG"].map(str::to_owned)];
        rows.extend(values.iter().map(|value| {
            let (state, source) = match value.state {
                State::Stored(source) => ("stored", Some(source)),
                State::Missing => ("missing", None),
                State::Unreadable(source) => ("cannot be decrypted", Some(source)),
            };
            let source = match source {
                Some(VaultSource::Project) => "project",
                Some(VaultSource::Environment) => "environment",
                None => "-",
            };
            let used = if value.used { "yes" } else { "no" };
            ["", value.name.as_str(), state, source, used].map(str::to_owned)
        }));
        f.write_str(&table(&rows))?;

        let gaps = gaps(values);
        let (own, shared): (Vec<_>, Vec<_>) = gaps
            .iter()
            .partition(|gap| matches!(gap, NoVaultValue::OwnUnreadable(_)));
        if !gaps.is_empty() {
            f.write_str("\n")?;
        }
        if !shared.is_empty() {
            f.write_str("\nstore what is missing with: wtctl vault set")?;
        }
        if !own.is_empty() {
            f.write_str(
                "\nstore one of the environment again with: wtctl vault set <name> --environment",
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for Remove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            owner,
            name,
            removed,
        } = self;
        if *removed {
            write!(f, "removed the value {name} of {owner}")
        } else {
            write!(f, "the vault has no value {name} for {owner}")
        }
    }
}
