use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use wtctl_config::Config;
use wtctl_model::{
    EnvironmentRecord, Generator, ListedResource, ListedValue, ResourceName, ResourceState,
    VariableName,
};
use wtctl_platform::Directories;

use super::error::Error;
use super::folder::Claim;
use super::newer_version::NewerVersion;
use super::pool::Standing;
use super::shown_suspension::ShownSuspension;
use super::state::State;
use super::table::table;
use super::time::Time;
use super::{client, config, folder, git, hooks};
use crate::orchestrator;
use crate::protocol::Asker;

pub(super) struct Worktree {
    path: PathBuf,
    branch: Option<String>,
    /// Whatever is wrong with one worktree, `all` still reports on the others.
    state: Result<State, Error>,
    /// The command was run in it.
    is_current: bool,
    /// How it stands in the pool, if it belongs to it and can be read.
    pool: Option<Standing>,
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
    leftovers: Option<Vec<Leftover>>,
    /// Those that the environment has, sorted by name.
    resources: Vec<Resource>,
    /// The namespaces whose create hooks the next `attach` runs, sorted. Without a config and
    /// hooks that can be used, nobody knows.
    hooks_due: Option<Vec<String>>,
    newer_version: Option<NewerVersion>,
    /// When the command ran, to tell how long ago the environment was suspended.
    #[serde(skip)]
    now: Time,
}

#[derive(Serialize)]
struct Resource {
    namespace: String,
    name: String,
    kind: String,
    state: Progress,
}

/// A generated value that the config no longer asks for.
#[derive(Serialize)]
struct Leftover {
    #[serde(flatten)]
    variable: VariableName,
    /// The values that the config asks for and that are replaced by the command that removes
    /// this one.
    #[serde(skip)]
    also_replaced: Vec<VariableName>,
}

/// How far a resource is.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Progress {
    Ready,
    Unfinished,
}

#[derive(Serialize)]
struct Port {
    #[serde(flatten)]
    variable: VariableName,
    #[serde(rename = "port")]
    number: u16,
}

pub(super) async fn current() -> Result<Current, Error> {
    let path = git::root().await?;
    let state = State::of(&path).await?;
    let (values, resources) = match state.environment() {
        Some(environment) => (
            client::values(environment.to_owned()).await?,
            client::resources(environment.to_owned()).await?,
        ),
        None => (Vec::new(), Vec::new()),
    };
    let in_force = config::in_force(&path, state.config()).await.ok();
    let hooks_due = match &in_force {
        Some(in_force) => {
            let new = resources.iter().filter(|listed| listed.is_new);
            let new: BTreeSet<_> = new.map(|listed| listed.record.name.clone()).collect();
            hooks::due(&path, &in_force.config, state.environment(), &new).await?
        }
        None => None,
    };
    Ok(Current {
        hooks_due,
        newer_version: NewerVersion::find(&Directories::from_env()?),
        leftovers: in_force.map(|it| leftovers(&it.config, &values)),
        ports: ports(values)?,
        resources: listed(resources),
        now: Time::now(),
        worktree: Worktree {
            state: Ok(state),
            branch: git::branch(&path).await?,
            pool: Standing::of(&path).await,
            path,
            is_current: true,
        },
    })
}

fn listed(mut resources: Vec<ListedResource>) -> Vec<Resource> {
    resources.sort_by(|a, b| a.record.name.cmp(&b.record.name));
    let resources = resources.into_iter();
    let resources = resources.map(|ListedResource { record, state, .. }| {
        let ResourceName { namespace, name } = record.name;
        Resource {
            namespace,
            name,
            kind: record.kind,
            state: match state {
                ResourceState::Ready => Progress::Ready,
                ResourceState::Creating | ResourceState::Renewing => Progress::Unfinished,
            },
        }
    });
    resources.collect()
}

fn leftovers(config: &Config, values: &[ListedValue]) -> Vec<Leftover> {
    let wanted = orchestrator::wanted_values(config);
    let wanted: HashSet<_> = wanted.into_iter().map(|wanted| wanted.variable).collect();
    let names = values.iter().map(|value| &value.variable);
    let (kept, left): (Vec<_>, Vec<_>) = names.partition(|name| wanted.contains(name));
    let left = left.into_iter().map(|variable| {
        // `rotate` replaces a variable in every variant.
        let is_same = |other: &VariableName| {
            (&other.namespace, &other.name) == (&variable.namespace, &variable.name)
        };
        let also_replaced = kept.iter().filter(|other| is_same(other));
        Leftover {
            variable: variable.clone(),
            also_replaced: also_replaced.map(|other| (*other).clone()).collect(),
        }
    });
    left.collect()
}

fn ports(values: Vec<ListedValue>) -> Result<Vec<Port>, Error> {
    let mut ports = Vec::new();
    for listed in values {
        match listed.generator {
            Generator::Port { .. } => {
                let value = listed.value.unwrap_or_default();
                let Ok(number) = value.parse() else {
                    let reason = format!("it says that {value:?} is a port");
                    return Err(client::wrong_answer(&reason));
                };
                ports.push(Port {
                    variable: listed.variable,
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
    worktrees: Vec<OfProject>,
    /// The environments that none of the worktrees has. Others can have them:
    /// a worktree of another clone, or a copy, which git does not list.
    unmatched: Vec<Unmatched>,
    /// When the command ran, to tell how long ago each environment was used.
    #[serde(skip)]
    now: Time,
}

/// A worktree among all others.
#[derive(Serialize)]
struct OfProject {
    #[serde(flatten)]
    worktree: Worktree,
    /// When a command in it last used its environment. For the worktree that a command runs in,
    /// this would always be now.
    last_used: Option<Time>,
}

impl From<Worktree> for OfProject {
    fn from(worktree: Worktree) -> Self {
        let last_used = worktree.record().and_then(|record| record.last_used);
        Self {
            last_used: last_used.map(Time::from_seconds),
            worktree,
        }
    }
}

#[derive(Serialize)]
struct Unmatched {
    environment: String,
    /// It may be out of date, because folders are moved and deleted without the
    /// server knowing.
    last_known_path: Option<String>,
    last_used: Option<Time>,
    suspended: Option<ShownSuspension>,
}

impl From<EnvironmentRecord> for Unmatched {
    fn from(record: EnvironmentRecord) -> Self {
        Self {
            environment: record.id,
            last_known_path: record.last_known_path,
            last_used: record.last_used.map(Time::from_seconds),
            suspended: record.suspension.map(ShownSuspension::from),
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
    let records = client::list_environments(Some(project.to_string())).await?;

    let mut worktrees = Vec::new();
    for (path, branch) in git::worktrees().await? {
        worktrees.push(Worktree {
            state: state(&path, &records).await?,
            is_current: folder::is_same(&path, &root),
            pool: Standing::of(&path).await,
            path,
            branch,
        });
    }
    if !worktrees.iter().any(|worktree| worktree.is_current) {
        worktrees.push(Worktree {
            state: state(&root, &records).await?,
            branch: git::branch(&root).await?,
            pool: Standing::of(&root).await,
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
        worktrees: worktrees.into_iter().map(OfProject::from).collect(),
        now: Time::now(),
    })
}

/// The outer error is one of the server, and concerns every worktree.
async fn state(path: &Path, known: &[EnvironmentRecord]) -> Result<Result<State, Error>, Error> {
    match folder::read(path) {
        // It can belong to another project than the one of the config, when the
        // worktree was attached with another config than it uses now.
        Ok(claim) => State::of_claim(claim, known, Asker::Onlooker).await.map(Ok),
        Err(error) => Ok(Err(error)),
    }
}

impl Worktree {
    fn environment(&self) -> Option<&str> {
        self.record().map(|record| record.id.as_str())
    }

    /// What the server keeps of its environment.
    fn record(&self) -> Option<&EnvironmentRecord> {
        self.state.as_ref().ok()?.record()
    }

    fn suspended(&self) -> Option<ShownSuspension> {
        self.record()?.suspension.map(ShownSuspension::from)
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
        let mut fields = serializer.serialize_struct("Worktree", 8)?;
        fields.serialize_field("worktree", &self.path.display().to_string())?;
        fields.serialize_field("branch", &self.branch)?;
        fields.serialize_field("environment", &self.environment())?;
        fields.serialize_field("state", state)?;
        fields.serialize_field("suspended", &self.suspended())?;
        fields.serialize_field("current", &self.is_current)?;
        fields.serialize_field("config", &self.config())?;
        fields.serialize_field("pool", &self.pool.as_ref().map(Standing::as_str))?;
        fields.end()
    }
}

impl fmt::Display for Worktree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let branch = self.branch.as_deref().unwrap_or("no branch");
        write!(f, "{} ({branch}) ", self.path.display())?;
        match &self.state {
            Ok(State::Attached { environment, .. }) => {
                write!(f, "is attached to environment {}", environment.id)
            }
            Ok(State::NotAttached) => {
                f.write_str("is not attached\nrun `wtctl attach` to give it an environment")
            }
            Ok(State::Copied) => f.write_str(
                "counts as a copy: its `.wtctl/local` folder was copied or recreated\n\
                 run `wtctl attach --override` to give it an environment of its own",
            ),
            Ok(State::Unknown { .. }) => f.write_str(
                "is not attached: the server does not know its environment\n\
                 run `wtctl attach` to give it a new one",
            ),
            Err(error) => write!(f, "is unreadable: {error}"),
        }?;
        if let Some(config) = self.config() {
            write!(f, "\nit uses the config {config}")?;
        }
        match &self.pool {
            Some(Standing::Free) => {
                f.write_str("\nit is free, and the next `wtctl lease` can take it")
            }
            Some(Standing::Unfinished(Ok(unfinished))) => {
                write!(f, "\n{}", unfinished.advice(&self.path))
            }
            Some(Standing::Unfinished(Err(error))) => write!(
                f,
                "\n`wtctl lease` does not hand it out, because it cannot tell whether there is \
                 unfinished work: {error}"
            ),
            Some(Standing::Leased) | None => Ok(()),
        }
    }
}

impl fmt::Display for Current {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.worktree)?;
        if let Some(suspended) = self.worktree.suspended() {
            write!(f, "\n{}", suspended.told(self.now))?;
        }
        for Port { variable, number } in &self.ports {
            write!(f, "\n{variable} has the port {number}")?;
        }
        for Resource {
            namespace,
            name,
            kind,
            state,
        } in &self.resources
        {
            write!(
                f,
                "\nthe resource {namespace}.{name} of the kind `{kind}` is "
            )?;
            f.write_str(match state {
                Progress::Ready => "ready",
                Progress::Unfinished => "unfinished; run `wtctl attach` to finish it",
            })?;
        }
        for namespace in self.hooks_due.iter().flatten() {
            write!(
                f,
                "\nthe create hooks of {namespace} are due; run `wtctl attach` to run them"
            )?;
        }
        for Leftover {
            variable,
            also_replaced,
        } in self.leftovers.iter().flatten()
        {
            write!(
                f,
                "\nthe config no longer asks for {variable}; run `wtctl rotate {} --namespace {}` \
                 to remove its value",
                variable.name, variable.namespace
            )?;
            if !also_replaced.is_empty() {
                let names: Vec<_> = also_replaced.iter().map(ToString::to_string).collect();
                write!(f, ", which also replaces {}", names.join(", "))?;
            }
        }
        match &self.newer_version {
            Some(newer) => write!(f, "\n\n{newer}"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Project {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let worktrees = || self.worktrees.iter().map(|it| &it.worktree);
        // A column that says nothing of any worktree is left out.
        let titled = |title, is_there| if is_there { title } else { "" };
        let has_environment = worktrees().any(|w| w.environment().is_some());
        let has_suspended = worktrees().any(|w| w.suspended().is_some());
        let has_pool = worktrees().any(|w| w.pool.is_some());
        let has_config = worktrees().any(|w| w.config().is_some());
        let header = [
            " ",
            "WORKTREE",
            "BRANCH",
            "ENVIRONMENT",
            titled("LAST USED", has_environment),
            titled("SUSPENDED", has_suspended),
            titled("POOL", has_pool),
            titled("CONFIG", has_config),
        ];
        let mut rows = vec![header.map(str::to_owned)];
        for OfProject {
            worktree,
            last_used,
        } in &self.worktrees
        {
            let state = match &worktree.state {
                Ok(State::Attached { environment, .. }) => &environment.id,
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
                match last_used {
                    Some(time) => time.ago(self.now).to_string(),
                    None if has_environment => "-".to_owned(),
                    None => String::new(),
                },
                match worktree.suspended() {
                    Some(suspended) => suspended.in_table(self.now),
                    None if has_suspended => "-".to_owned(),
                    None => String::new(),
                },
                match &worktree.pool {
                    Some(standing) => standing.as_str().to_owned(),
                    None if has_pool => "-".to_owned(),
                    None => String::new(),
                },
                worktree.config().unwrap_or_default(),
            ]);
        }
        f.write_str(&table(&rows))?;
        if self.unmatched.is_empty() {
            return Ok(());
        }

        f.write_str("\n\nno worktree here has these environments:\n")?;
        let has_suspended = self.unmatched.iter().any(|it| it.suspended.is_some());
        let header = [
            "",
            "ENVIRONMENT",
            "LAST USED",
            titled("SUSPENDED", has_suspended),
            "LAST KNOWN PATH",
        ];
        let mut rows = vec![header.map(str::to_owned)];
        for unmatched in &self.unmatched {
            let last_used = unmatched
                .last_used
                .map(|time| time.ago(self.now).to_string());
            rows.push([
                String::new(),
                unmatched.environment.clone(),
                last_used.unwrap_or_else(|| "-".to_owned()),
                match unmatched.suspended {
                    Some(suspended) => suspended.in_table(self.now),
                    None if has_suspended => "-".to_owned(),
                    None => String::new(),
                },
                unmatched
                    .last_known_path
                    .clone()
                    .unwrap_or_else(|| "-".to_owned()),
            ]);
        }
        f.write_str(&table(&rows))
    }
}
