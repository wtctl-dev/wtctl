use std::fmt;
use std::io::{self, IsTerminal, Read};

use serde::Serialize;
use tokio::task::block_in_place;
use wtctl_config::Config;
use wtctl_model::{VaultName, VaultValue};
use wtctl_platform::{AskError, HiddenInput};

use super::error::Error;
use super::table::table;
use super::{client, config, folder, git};
use crate::orchestrator::{self, NoVaultValue, Standing, State};

#[derive(Serialize)]
pub(super) struct Set {
    project: String,
    stored: Vec<VaultName>,
    /// Those that were asked for and that nobody gave.
    #[serde(skip)]
    skipped: Vec<VaultName>,
}

#[derive(Serialize)]
pub(super) struct List {
    project: String,
    values: Vec<Standing>,
}

#[derive(Serialize)]
pub(super) struct Remove {
    project: String,
    name: VaultName,
    removed: bool,
}

/// Stores one value, or without a name every one that is missing.
pub(super) async fn set(name: Option<VaultName>) -> Result<Set, Error> {
    let config = in_force().await?;
    let project = config.project.to_string();
    let Some(name) = name else {
        return set_missing(&config, project).await;
    };
    let typed = if io::stdin().is_terminal() {
        let mut terminal = open_terminal()?;
        ask(&mut terminal, &name, "")?
    } else {
        block_in_place(read_input).map_err(|error| Error::VaultValueInvalid {
            name: name.clone(),
            reason: format!("standard input cannot be read: {error}"),
        })?
    };
    store(&project, &name, typed).await?;
    Ok(Set {
        project,
        stored: vec![name],
        skipped: Vec::new(),
    })
}

/// Each value is stored as soon as it is typed, so that whoever stops halfway keeps
/// what there is.
async fn set_missing(config: &Config, project: String) -> Result<Set, Error> {
    let missing = gaps(&standings(config).await?);
    let mut set = Set {
        project,
        stored: Vec::new(),
        skipped: Vec::new(),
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
        let typed = ask(&mut terminal, name, ", or nothing to skip it")?;
        if typed.is_empty() {
            set.skipped.push(name.clone());
        } else {
            store(&set.project, name, typed).await?;
            set.stored.push(name.clone());
        }
    }
    Ok(set)
}

pub(super) async fn list_values() -> Result<List, Error> {
    let config = in_force().await?;
    Ok(List {
        project: config.project.to_string(),
        values: standings(&config).await?,
    })
}

pub(super) async fn remove(name: VaultName) -> Result<Remove, Error> {
    let project = in_force().await?.project.to_string();
    let removed = client::remove_vault_value(project.clone(), name.clone()).await?;
    Ok(Remove {
        project,
        name,
        removed,
    })
}

/// The values that the config refers to and does not get, sorted by name. It needs
/// a server only if the config refers to any.
pub(super) async fn missing(config: &Config) -> Result<Vec<NoVaultValue>, Error> {
    let refers_to_vault = !orchestrator::standings(config, Vec::new()).is_empty();
    Ok(if refers_to_vault {
        gaps(&standings(config).await?)
    } else {
        Vec::new()
    })
}

fn gaps(standings: &[Standing]) -> Vec<NoVaultValue> {
    standings.iter().filter_map(Standing::gap).collect()
}

async fn standings(config: &Config) -> Result<Vec<Standing>, Error> {
    let listed = client::list_vault_values(config.project.to_string()).await?;
    Ok(orchestrator::standings(config, listed))
}

/// The config of the current worktree, which does not have to be attached.
async fn in_force() -> Result<Config, Error> {
    let root = git::root().await?;
    let claim = folder::read(&root)?;
    Ok(config::in_force(&root, claim.config()).await?.config)
}

async fn store(project: &str, name: &VaultName, value: Vec<u8>) -> Result<(), Error> {
    let value = VaultValue::try_from(value).map_err(|error| Error::VaultValueInvalid {
        name: name.clone(),
        reason: error.to_string(),
    })?;
    client::set_vault_value(project.to_owned(), name.clone(), value).await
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

fn ask(terminal: &mut HiddenInput, name: &VaultName, hint: &str) -> Result<Vec<u8>, Error> {
    let question = format!("value for {name}{hint}: ");
    block_in_place(|| terminal.ask(&question)).map_err(|error| match error {
        AskError::Terminal(error) => no_answer(&error),
        AskError::SeveralLines | AskError::ControlCharacter => Error::VaultValueInvalid {
            name: name.clone(),
            reason: format!(
                "{error}; give such a value on standard input, as in \
                 `<command> | wtctl vault set {name}`"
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
            project,
            stored,
            skipped,
        } = self;
        match (stored.is_empty(), skipped.is_empty()) {
            (true, true) => write!(
                f,
                "nothing is missing: the vault has every value that the config of project \
                 {project} refers to"
            ),
            (true, false) => write!(f, "stored nothing; still missing: {}", list(skipped)),
            (false, true) => write!(f, "stored for project {project}: {}", list(stored)),
            (false, false) => write!(
                f,
                "stored for project {project}: {}\nstill missing: {}",
                list(stored),
                list(skipped)
            ),
        }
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
        let mut rows = vec![["", "NAME", "STATE", "USED BY THE CONFIG"].map(str::to_owned)];
        rows.extend(values.iter().map(|value| {
            let state = match value.state {
                State::Stored => "stored",
                State::Missing => "missing",
                State::Unreadable => "cannot be decrypted",
            };
            let used = if value.used { "yes" } else { "no" };
            ["", value.name.as_str(), state, used].map(str::to_owned)
        }));
        f.write_str(&table(&rows))?;
        if values.iter().any(|value| value.gap().is_some()) {
            f.write_str("\n\nstore what is missing with: wtctl vault set")?;
        }
        Ok(())
    }
}

impl fmt::Display for Remove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            project,
            name,
            removed,
        } = self;
        if *removed {
            write!(f, "removed the value {name} of project {project}")
        } else {
            write!(f, "the vault has no value {name} for project {project}")
        }
    }
}
