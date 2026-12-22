//! Installs the skill that teaches coding agents to use wtctl, and removes it.

mod list;

use std::fmt;
use std::path::PathBuf;

use serde::Serialize;
use wtctl_skill::{Action, Change, Harness, Place, Skills};

use super::args::SkillRemove;
use super::error::Error;

/// What a command has done about the skill, sorted by path.
#[derive(Serialize)]
pub(super) struct Report {
    skills: Vec<Skill>,
}

#[derive(Serialize)]
struct Skill {
    path: String,
    /// The names of those that read it.
    agents: Vec<&'static str>,
    #[serde(skip)]
    labels: Vec<&'static str>,
    action: Action,
}

/// Installs the skill for these agents, or for those that somebody ticks in a list.
pub(super) async fn install(agents: Option<Vec<&'static Harness>>) -> Result<Report, Error> {
    let home = home()?;
    let skills = Skills::in_home(&home);
    let results = match agents {
        Some(agents) => skills.install(&agents)?,
        None => skills.install_only(&list::choose(&skills, &home).await?)?,
    };
    Report::new(results)
}

pub(super) fn remove(which: SkillRemove) -> Result<Report, Error> {
    let skills = Skills::in_home(&home()?);
    let results = match which.agents {
        Some(agents) => skills.remove(&agents)?,
        None => skills.remove_all()?,
    };
    Report::new(results)
}

/// Whether the skill is installed for any agent. When that cannot be told, it is not.
pub(super) fn is_installed() -> bool {
    let is_there = |place: &Place| place.is_installed().unwrap_or(false);
    home().is_ok_and(|home| Skills::in_home(&home).places().iter().any(is_there))
}

fn home() -> Result<PathBuf, Error> {
    wtctl_platform::home().ok_or(Error::NoHome)
}

impl Report {
    /// Fails when the skill could not be seen to in one of the places.
    fn new(results: Vec<Result<Change, wtctl_skill::Error>>) -> Result<Self, Error> {
        let mut skills = Vec::new();
        let mut failures = Vec::new();
        for result in results {
            match result {
                Ok(change) => skills.push(Skill::from(change)),
                Err(error) => failures.push(error),
            }
        }
        let report = Self { skills };
        if failures.is_empty() {
            Ok(report)
        } else {
            Err(Error::SkillIncomplete {
                failures,
                done: report.lines(),
            })
        }
    }

    /// One for each place.
    fn lines(&self) -> Vec<String> {
        self.skills.iter().map(Skill::to_string).collect()
    }
}

impl From<Change> for Skill {
    fn from(change: Change) -> Self {
        Self {
            path: change.path.display().to_string(),
            agents: change.harnesses.iter().map(|h| h.name).collect(),
            labels: change.harnesses.iter().map(|h| h.label).collect(),
            action: change.action,
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.skills.is_empty() {
            return f.write_str("the skill is installed for no agent");
        }
        f.write_str(&self.lines().join("\n"))
    }
}

impl fmt::Display for Skill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let done = match self.action {
            Action::Installed => "installed the skill",
            Action::Updated => "updated the skill",
            Action::Unchanged => "the skill is up to date",
            Action::Removed => "removed the skill",
            Action::NotInstalled => "the skill was not installed",
        };
        write!(f, "{done} for ")?;
        match self.labels.as_slice() {
            [labels @ .., last] if !labels.is_empty() => {
                write!(f, "{} and {last}", labels.join(", "))
            }
            labels => f.write_str(&labels.concat()),
        }?;
        write!(f, ": {}", self.path)
    }
}
