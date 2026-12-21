use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use wtctl_config::Config;
use wtctl_model::{EnvironmentRecord, GeneratedValue, Generator, VariableName};

use super::error::Error;
use super::folder::Claim;
use super::state::State;
use super::time::Time;
use super::{client, config, folder, git};
use crate::orchestrator;
use crate::protocol::Asker;

pub(super) struct Worktree {
    path: PathBuf,
    branch: Option<String>,
    /// Whatever is wrong with one worktree, `all` still reports on the others.
    state: Result<State, Error>,
    /// The command was run in it.
    is_current: bool,
}

#[derive(Serialize)]
pub(super) struct Current {
    #[serde(flatten)]
    worktree: Worktree,
    /// Those that the environment has, also when the config no longer asks for
    /// them.
    ports: Vec<Port>,
    /// The generated values that the config no longer asks for. Without a config
    /// that can be used, nobody knows.
    leftovers: Option<Vec<VariableName>>,
}

#[derive(Serialize)]
struct Port {
    namespace: String,
    /// The name of the variable.
    name: String,
    #[serde(rename = "port")]
    number: u16,
}

pub(super) async fn current() -> Result<Current, Error> {
    let path = git::root().await?;
    let state = State::of(&path).await?;
    let values = match state.environment() {
        Some(environment) => client::values(environment.to_owned()).await?,
        None => Vec::new(),
    };
    let in_force = config::in_force(&path, state.config()).await;
    Ok(Current {
        leftovers: in_force.ok().map(|it| leftovers(&it.config, &values)),
        ports: ports(values)?,
        worktree: Worktree {
            state: Ok(state),
            branch: git::branch().await?,
            path,
            is_current: true,
        },
    })
}

fn leftovers(config: &Config, values: &[GeneratedValue]) -> Vec<VariableName> {
    let wanted = orchestrator::wanted_values(config);
    let wanted: HashSet<_> = wanted.into_iter().map(|wanted| wanted.variable).collect();
    let names = values.iter().map(|value| &value.variable);
    names
        .filter(|name| !wanted.contains(name))
        .cloned()
        .collect()
}

fn ports(values: Vec<GeneratedValue>) -> Result<Vec<Port>, Error> {
    let mut ports = Vec::new();
    for made in values {
        match made.generator {
            Generator::Port { .. } => {
                let Ok(number) = made.value.parse() else {
                    let reason = format!("it says that {:?} is a port", made.value);
                    return Err(client::wrong_answer(&reason));
                };
                ports.push(Port {
                    namespace: made.variable.namespace,
                    name: made.variable.name,
                    number,
                });
            }
            Generator::Text { .. } => {}
        }
    }
    Ok(ports)
}

#[derive(Serialize)]
pub(super) struct Project {
    worktrees: Vec<Worktree>,
    /// The environments that none of the worktrees has. Others can have them:
    /// a worktree of another clone, or a copy, which git does not list.
    unmatched: Vec<Unmatched>,
    /// When the command ran, to tell how long ago each environment was used.
    #[serde(skip)]
    now: Time,
}

#[derive(Serialize)]
struct Unmatched {
    environment: String,
    /// It may be out of date, because folders are moved and deleted without the
    /// server knowing.
    last_known_path: Option<String>,
    last_used: Option<Time>,
}

impl From<EnvironmentRecord> for Unmatched {
    fn from(record: EnvironmentRecord) -> Self {
        Self {
            environment: record.id,
            last_known_path: record.last_known_path,
            last_used: record.last_used.map(Time::from_seconds),
        }
    }
}

pub(super) async fn all() -> Result<Project, Error> {
    let root = git::root().await?;
    // If this cannot be read, the worktree is listed as unreadable.
    let claim = folder::read(&root).unwrap_or(Claim::NoEnvironment);
    let project = config::in_force(&root, claim.config())
        .await?
        .config
        .project;
    let records = client::list_environments(project.to_string()).await?;
    let known: Vec<_> = records.iter().map(|record| record.id.clone()).collect();

    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let current = real(&root);
    let mut worktrees = Vec::new();
    for (path, branch) in git::worktrees().await? {
        worktrees.push(Worktree {
            state: state(&path, &known).await?,
            is_current: real(&path) == current,
            path,
            branch,
        });
    }
    if !worktrees.iter().any(|worktree| worktree.is_current) {
        worktrees.push(Worktree {
            state: state(&root, &known).await?,
            branch: git::branch().await?,
            path: root,
            is_current: true,
        });
    }

    let is_unmatched = |record: &EnvironmentRecord| {
        worktrees
            .iter()
            .all(|worktree| worktree.environment() != Some(&record.id))
    };
    let unmatched = records.into_iter().filter(is_unmatched);
    Ok(Project {
        unmatched: unmatched.map(Unmatched::from).collect(),
        worktrees,
        now: Time::now(),
    })
}

/// The outer error is one of the server, and concerns every worktree.
async fn state(path: &Path, known: &[String]) -> Result<Result<State, Error>, Error> {
    match folder::read(path) {
        // It can belong to another project than the one of the config, when the
        // worktree was attached with another config than it uses now.
        Ok(claim) => State::of_claim(claim, known, Asker::Onlooker).await.map(Ok),
        Err(error) => Ok(Err(error)),
    }
}

impl Worktree {
    fn environment(&self) -> Option<&str> {
        self.state.as_ref().ok()?.environment()
    }

    fn config(&self) -> Option<String> {
        let config = self.state.as_ref().ok()?.config()?;
        Some(config.display().to_string())
    }
}

impl Serialize for Worktree {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = match self.state {
            Ok(State::Attached { .. }) => "attached",
            Ok(State::NotAttached) => "not_attached",
            Ok(State::Copied) => "copied",
            Ok(State::Unknown { .. }) => "unknown",
            Err(_) => "unreadable",
        };
        let mut fields = serializer.serialize_struct("Worktree", 6)?;
        fields.serialize_field("worktree", &self.path.display().to_string())?;
        fields.serialize_field("branch", &self.branch)?;
        fields.serialize_field("environment", &self.environment())?;
        fields.serialize_field("state", state)?;
        fields.serialize_field("current", &self.is_current)?;
        fields.serialize_field("config", &self.config())?;
        fields.end()
    }
}

impl fmt::Display for Worktree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let branch = self.branch.as_deref().unwrap_or("no branch");
        write!(f, "{} ({branch}) ", self.path.display())?;
        match &self.state {
            Ok(State::Attached { environment, .. }) => {
                write!(f, "is attached to environment {environment}")
            }
            Ok(State::NotAttached) => {
                f.write_str("is not attached\nrun `wtctl attach` to give it an environment")
            }
            Ok(State::Copied) => f.write_str(
                "counts as a copy: its `.wtctl` folder was copied or recreated\n\
                 run `wtctl attach --override` to give it an environment of its own",
            ),
            Ok(State::Unknown { .. }) => f.write_str(
                "is not attached: the server does not know its environment\n\
                 run `wtctl attach` to give it a new one",
            ),
            Err(error) => write!(f, "is unreadable: {error}"),
        }?;
        match self.config() {
            Some(config) => write!(f, "\nit uses the config {config}"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Current {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.worktree)?;
        for Port {
            namespace,
            name,
            number,
        } in &self.ports
        {
            write!(f, "\n{namespace}.{name} has the port {number}")?;
        }
        for name in self.leftovers.iter().flatten() {
            write!(
                f,
                "\nthe config no longer asks for {name}; run `wtctl rotate {} --namespace {}` to \
                 remove its value",
                name.name, name.namespace
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for Project {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let has_config = self.worktrees.iter().any(|w| w.config().is_some());
        let config = if has_config { "CONFIG" } else { "" };
        let mut rows = vec![[" ", "WORKTREE", "BRANCH", "ENVIRONMENT", config].map(str::to_owned)];
        for worktree in &self.worktrees {
            let state = match &worktree.state {
                Ok(State::Attached { environment, .. }) => environment,
                Ok(State::NotAttached) => "not attached",
                Ok(State::Copied) => "copied",
                Ok(State::Unknown { .. }) => "unknown",
                Err(_) => "unreadable",
            };
            rows.push([
                if worktree.is_current { "*" } else { " " }.to_owned(),
                worktree.path.display().to_string(),
                worktree.branch.clone().unwrap_or_else(|| "-".to_owned()),
                state.to_owned(),
                worktree.config().unwrap_or_default(),
            ]);
        }
        f.write_str(&table(&rows))?;
        if self.unmatched.is_empty() {
            return Ok(());
        }

        f.write_str("\n\nno worktree here has these environments:\n")?;
        let mut rows = vec![["", "ENVIRONMENT", "LAST USED", "LAST KNOWN PATH"].map(str::to_owned)];
        for unmatched in &self.unmatched {
            let last_used = unmatched
                .last_used
                .map(|time| time.ago(self.now).to_string());
            rows.push([
                String::new(),
                unmatched.environment.clone(),
                last_used.unwrap_or_else(|| "-".to_owned()),
                unmatched
                    .last_known_path
                    .clone()
                    .unwrap_or_else(|| "-".to_owned()),
            ]);
        }
        f.write_str(&table(&rows))
    }
}

/// Lines up the columns of `rows`. The first column is a mark of one character,
/// and the last one is not padded.
fn table<const N: usize>(rows: &[[String; N]]) -> String {
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max();
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            let cells = row.iter().enumerate().skip(1).map(|(column, cell)| {
                let width = if column + 1 == N {
                    0
                } else {
                    width(column).unwrap_or(0)
                };
                format!("{cell:<width$}")
            });
            let line = format!("{:<1} {}", row[0], cells.collect::<Vec<_>>().join("  "));
            line.trim_end().to_owned()
        })
        .collect();
    lines.join("\n")
}
