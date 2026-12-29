use std::sync::Arc;

use rusqlite::{OptionalExtension, Row, Transaction};
use wtctl_model::{EnvironmentRecord, Id, ResourceRecord, Suspension};

use crate::generated_value::Values;
use crate::resource::Resources;
use crate::{ChangeError, Registry, hooks, suspension, vault_value};

/// The environments of every project.
impl Registry {
    /// Records a new environment of `project`, and returns the ID it made up.
    /// For an `attempt` it has seen before, it returns the ID it gave then.
    /// `path` is the root of the worktree.
    pub async fn create_environment(
        &self,
        project: &str,
        attempt: &str,
        path: &str,
    ) -> Result<String, ChangeError> {
        loop {
            let mut bytes = [0; 8];
            getrandom::fill(&mut bytes)?;
            let id = Id::from_random(bytes).to_string();
            let (project, attempt, path) =
                (project.to_owned(), attempt.to_owned(), path.to_owned());

            let recorded = self
                .change(move |transaction| {
                    transaction.execute(
                        "INSERT INTO environment (id, project, attempt) VALUES (?1, ?2, ?3)
                         ON CONFLICT DO NOTHING",
                        [&id, &project, &attempt],
                    )?;
                    let recorded: Option<String> = transaction
                        .query_row(
                            "SELECT id FROM environment WHERE attempt = ?1",
                            [&attempt],
                            |row| row.get(0),
                        )
                        .optional()?;
                    if let Some(id) = &recorded {
                        record_use(transaction, id, Some(&path))?;
                    }
                    Ok::<_, rusqlite::Error>(recorded)
                })
                .await?;
            // There is none when another environment has the ID already.
            if let Some(id) = recorded {
                return Ok(id);
            }
        }
    }

    /// The environment, if there is one. It does not count as a use.
    pub async fn environment(&self, id: String) -> Result<Option<EnvironmentRecord>, ChangeError> {
        self.change(move |transaction| find(transaction, &id)).await
    }

    /// Records that a command in its worktree has used the environment, and
    /// returns it, if there is one.
    pub async fn use_environment(
        &self,
        id: String,
    ) -> Result<Option<EnvironmentRecord>, ChangeError> {
        self.change(move |transaction| {
            record_use(transaction, &id, None)?;
            find(transaction, &id)
        })
        .await
    }

    /// The environments of `project`, or of every project without one, sorted by
    /// project and then by ID. It does not count as a use.
    pub async fn environments(
        &self,
        project: Option<String>,
    ) -> Result<Vec<EnvironmentRecord>, ChangeError> {
        self.change(move |transaction| {
            transaction
                .prepare(&format!(
                    "{SELECT} WHERE ?1 IS NULL OR project = ?1 ORDER BY project, id"
                ))?
                .query_map([project], record)?
                .collect()
        })
        .await
    }

    /// Removes the environment and all that it has, and returns what it kept of
    /// it. There is nothing to return when there was no such environment.
    ///
    /// `settled` are the resources that the caller has removed or left behind. It
    /// fails when the environment has another one, which nobody could find again.
    pub async fn remove_environment(
        &self,
        id: String,
        settled: Vec<ResourceRecord>,
    ) -> Result<Option<EnvironmentRecord>, ChangeError> {
        let vault = Arc::clone(&self.vault);
        self.change(move |transaction| {
            Resources::new(transaction, &vault, &id).forget_all(&settled)?;
            Values::new(transaction, &vault, &id).destroy_all()?;
            vault_value::destroy_all_of(transaction, &id)?;
            hooks::forget_all_of(transaction, &id)?;
            let removed = find(transaction, &id)?;
            suspension::forget(transaction, &id)?;
            transaction.execute("DELETE FROM environment WHERE id = ?1", [id])?;
            Ok::<_, ChangeError>(removed)
        })
        .await
    }
}

/// The columns that `record` reads, in that order.
const SELECT: &str = "SELECT id, project, last_known_path, last_used, since, is_finished
    FROM environment LEFT JOIN suspension ON environment = id";

fn record(row: &Row<'_>) -> rusqlite::Result<EnvironmentRecord> {
    let since: Option<i64> = row.get(4)?;
    let suspension = match since {
        Some(since) => Some(Suspension {
            since,
            finished: row.get(5)?,
        }),
        None => None,
    };
    Ok(EnvironmentRecord {
        id: row.get(0)?,
        project: row.get(1)?,
        last_known_path: row.get(2)?,
        last_used: row.get(3)?,
        suspension,
    })
}

pub(crate) fn find(
    transaction: &Transaction<'_>,
    id: &str,
) -> rusqlite::Result<Option<EnvironmentRecord>> {
    transaction
        .query_row(&format!("{SELECT} WHERE id = ?1"), [id], record)
        .optional()
}

/// Fails when there is no such environment.
pub(crate) fn require(transaction: &Transaction<'_>, id: &str) -> Result<(), ChangeError> {
    if exists(transaction, id)? {
        Ok(())
    } else {
        Err(ChangeError::NoEnvironment)
    }
}

pub(crate) fn exists(transaction: &Transaction<'_>, id: &str) -> rusqlite::Result<bool> {
    transaction
        .prepare("SELECT 1 FROM environment WHERE id = ?1")?
        .exists([id])
}

/// Records that a command in the worktree has used the environment, and returns
/// whether there is one. `path` is the root of the worktree, which only
/// `attach` gives.
pub(crate) fn record_use(
    transaction: &Transaction<'_>,
    id: &str,
    path: Option<&str>,
) -> rusqlite::Result<bool> {
    // To the minute is enough. An agent can run `exec` many times a minute, and
    // each would otherwise be a write to disk. A time ahead of the clock was
    // recorded before the clock was set back.
    transaction.execute(
        "UPDATE environment SET last_used = unixepoch()
         WHERE id = ?1
           AND (last_used IS NULL OR last_used NOT BETWEEN unixepoch() - 60 AND unixepoch())",
        [id],
    )?;
    if let Some(path) = path {
        transaction.execute(
            "UPDATE environment SET last_known_path = ?2 WHERE id = ?1",
            [id, path],
        )?;
    }
    exists(transaction, id)
}

#[cfg(test)]
mod tests {
    use wtctl_model::InUse;

    use super::*;
    use crate::testing::open;

    async fn registry() -> (tempfile::TempDir, Registry) {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        (dir, registry)
    }

    async fn listed(registry: &Registry) -> Vec<EnvironmentRecord> {
        registry.environments(Some("app".to_owned())).await.unwrap()
    }

    /// Sets when the environments were last used to this many seconds ago.
    async fn used_ago(registry: &Registry, seconds: i64) -> i64 {
        registry
            .change(move |transaction| {
                transaction.execute(
                    "UPDATE environment SET last_used = unixepoch() - ?1",
                    [seconds],
                )?;
                transaction.query_row("SELECT max(last_used) FROM environment", [], |row| {
                    row.get(0)
                })
            })
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn the_same_attempt_gives_the_same_environment() {
        let (_dir, registry) = registry().await;
        let first = registry.create_environment("app", "1", "/w").await.unwrap();
        let again = registry.create_environment("app", "1", "/w").await.unwrap();
        let other = registry.create_environment("app", "2", "/w").await.unwrap();

        assert_eq!(first, again);
        assert_ne!(first, other);
        assert_eq!(listed(&registry).await.len(), 2);
    }

    #[tokio::test]
    async fn only_the_named_environment_is_removed_and_twice_is_fine() {
        let (_dir, registry) = registry().await;
        let kept = registry.create_environment("app", "1", "/w").await.unwrap();
        let removed = registry.create_environment("app", "2", "/w").await.unwrap();

        for was_there in [true, false] {
            let answer = registry
                .remove_environment(removed.clone(), Vec::new())
                .await
                .unwrap();
            assert_eq!(
                answer.map(|record| record.id),
                was_there.then(|| removed.clone())
            );
            let gone = registry.environment(removed.clone()).await.unwrap();
            assert_eq!(gone, None);
        }
        assert!(registry.environment(kept).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn a_project_has_only_its_own_environments_and_all_have_every_one() {
        let (_dir, registry) = registry().await;
        let other = registry.create_environment("zed", "1", "/w").await.unwrap();
        let own = registry.create_environment("app", "2", "/w").await.unwrap();

        let ids: Vec<_> = listed(&registry).await.into_iter().map(|e| e.id).collect();
        assert_eq!(ids, std::slice::from_ref(&own));

        let every = registry.environments(None).await.unwrap().into_iter();
        let every: Vec<_> = every.map(|e| (e.project, e.id)).collect();
        assert_eq!(every, [("app".to_owned(), own), ("zed".to_owned(), other)]);
    }

    #[tokio::test]
    async fn a_use_is_recorded_once_a_minute() {
        let (_dir, registry) = registry().await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        let last_used = async || listed(&registry).await[0].last_used.unwrap();

        // A minute ago, or set back an hour.
        for seconds in [61, -3600] {
            let before = used_ago(&registry, seconds).await;
            assert!(
                registry
                    .use_environment(id.clone())
                    .await
                    .unwrap()
                    .is_some()
            );
            let after = last_used().await;
            assert!((before + seconds - 1..=before + seconds + 1).contains(&after));
        }

        let recent = used_ago(&registry, 30).await;
        registry.use_environment(id.clone()).await.unwrap();
        let made = registry
            .make_values(id.clone(), Vec::new(), InUse::Replace, None)
            .await;
        made.unwrap();
        assert_eq!(last_used().await, recent);

        let old = used_ago(&registry, 61).await;
        registry.environment(id.clone()).await.unwrap();
        registry.environments(None).await.unwrap();
        assert_eq!(last_used().await, old);
    }

    #[tokio::test]
    async fn the_path_is_the_one_attach_gave_last() {
        let (_dir, registry) = registry().await;
        let id = registry.create_environment("app", "1", "/a").await.unwrap();
        let path = async || listed(&registry).await[0].last_known_path.clone();
        assert_eq!(path().await.as_deref(), Some("/a"));

        registry.use_environment(id.clone()).await.unwrap();
        let made = registry
            .make_values(id.clone(), Vec::new(), InUse::Replace, None)
            .await;
        made.unwrap();
        assert_eq!(path().await.as_deref(), Some("/a"));

        let moved = Some("/b".to_owned());
        let made = registry
            .make_values(id, Vec::new(), InUse::Replace, moved.clone())
            .await;
        made.unwrap();
        assert_eq!(path().await, moved);
    }
}
