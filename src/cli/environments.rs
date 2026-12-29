use std::fmt;

use serde::Serialize;
use wtctl_model::EnvironmentRecord;

use super::client;
use super::error::Error;
use super::shown_suspension::ShownSuspension;
use super::table::table;
use super::time::Time;

#[derive(Serialize)]
pub(super) struct Environments {
    /// By project, then by last known path, with those without one last, so
    /// that the environments of one clone are together.
    environments: Vec<Environment>,
    /// When the command ran, to tell how long ago each environment was used.
    #[serde(skip)]
    now: Time,
}

#[derive(Serialize)]
struct Environment {
    project: String,
    #[serde(rename = "environment")]
    id: String,
    /// It may be out of date, because folders are moved and deleted without the
    /// server knowing.
    last_known_path: Option<String>,
    last_used: Option<Time>,
    suspended: Option<ShownSuspension>,
}

impl Environment {
    fn order(&self) -> (&str, bool, Option<&str>, &str) {
        let path = self.last_known_path.as_deref();
        (&self.project, path.is_none(), path, &self.id)
    }
}

impl From<EnvironmentRecord> for Environment {
    fn from(record: EnvironmentRecord) -> Self {
        Self {
            project: record.project,
            id: record.id,
            last_known_path: record.last_known_path,
            last_used: record.last_used.map(Time::from_seconds),
            suspended: record.suspension.map(ShownSuspension::from),
        }
    }
}

/// Every environment the server knows, of every project. It works in any folder,
/// because the clone of an environment may be gone.
pub(super) async fn all() -> Result<Environments, Error> {
    let records = client::list_environments(None).await?;
    let mut environments: Vec<_> = records.into_iter().map(Environment::from).collect();
    environments.sort_by(|a, b| a.order().cmp(&b.order()));
    Ok(Environments {
        environments,
        now: Time::now(),
    })
}

impl fmt::Display for Environments {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.environments.is_empty() {
            return f.write_str("the server knows no environment");
        }
        let is_any_suspended = self.environments.iter().any(|e| e.suspended.is_some());
        let header = [
            "",
            "PROJECT",
            "ENVIRONMENT",
            "LAST USED",
            if is_any_suspended { "SUSPENDED" } else { "" },
            "LAST KNOWN PATH",
        ];
        let mut rows = vec![header.map(str::to_owned)];
        for environment in &self.environments {
            let last_used = environment.last_used.map(|t| t.ago(self.now).to_string());
            rows.push([
                String::new(),
                environment.project.clone(),
                environment.id.clone(),
                last_used.unwrap_or_else(|| "-".to_owned()),
                match environment.suspended {
                    Some(suspended) => suspended.in_table(self.now),
                    None if is_any_suspended => "-".to_owned(),
                    None => String::new(),
                },
                environment
                    .last_known_path
                    .clone()
                    .unwrap_or_else(|| "-".to_owned()),
            ]);
        }
        f.write_str(&table(&rows))?;
        f.write_str("\n\nremove one with: wtctl cleanup <id>")
    }
}
