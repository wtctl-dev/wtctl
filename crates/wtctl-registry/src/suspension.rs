//! Which environments are suspended. Nothing else knows what their table looks like, apart from
//! the query that reads an environment.
//!
//! Whether anything has really stopped, only the caller knows.

use rusqlite::Transaction;
use wtctl_model::Suspension;

use crate::{ChangeError, Registry, environment};

impl Registry {
    /// Records that the resources of the environment are about to be stopped, or started again.
    /// Either way, any part of them can run from then on. A suspension that has begun before
    /// keeps its time. It fails when there is no such environment, and does not count as a use
    /// of it.
    pub async fn begin_suspension(&self, environment: String) -> Result<(), ChangeError> {
        self.change(move |transaction| {
            environment::require(transaction, &environment)?;
            transaction.execute(
                "INSERT INTO suspension (environment, since, is_finished)
                 VALUES (?1, unixepoch(), 0)
                 ON CONFLICT DO UPDATE SET is_finished = 0",
                [environment],
            )?;
            Ok::<_, ChangeError>(())
        })
        .await
    }

    /// Records that everything has stopped, and returns the suspension. There is nothing when
    /// none has begun. It fails when there is no such environment.
    pub async fn finish_suspension(
        &self,
        environment: String,
    ) -> Result<Option<Suspension>, ChangeError> {
        self.change(move |transaction| {
            transaction.execute(
                "UPDATE suspension SET is_finished = 1 WHERE environment = ?1",
                [&environment],
            )?;
            let record = environment::find(transaction, &environment)?;
            let record = record.ok_or(ChangeError::NoEnvironment)?;
            Ok::<_, ChangeError>(record.suspension)
        })
        .await
    }

    /// Records that everything runs again. It succeeds too when the environment is not suspended,
    /// and fails when there is none.
    pub async fn end_suspension(&self, environment: String) -> Result<(), ChangeError> {
        self.change(move |transaction| {
            environment::require(transaction, &environment)?;
            Ok::<_, ChangeError>(forget(transaction, &environment)?)
        })
        .await
    }
}

/// Also for an environment that is about to be removed.
pub(crate) fn forget(transaction: &Transaction<'_>, environment: &str) -> rusqlite::Result<()> {
    transaction.execute(
        "DELETE FROM suspension WHERE environment = ?1",
        [environment],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::open;

    #[tokio::test]
    async fn a_suspension_keeps_its_time_until_it_ends() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        let other = registry.create_environment("app", "2", "/w").await.unwrap();
        let suspension = async |id: &String| {
            let record = registry.environment(id.clone()).await.unwrap();
            record.unwrap().suspension
        };
        assert_eq!(suspension(&id).await, None);

        registry.begin_suspension(id.clone()).await.unwrap();
        assert!(!suspension(&id).await.unwrap().finished);
        let set = registry.change(|transaction| {
            transaction.execute("UPDATE suspension SET since = 1797588240", [])
        });
        set.await.unwrap();
        for finished in [true, false] {
            let expected = Some(Suspension {
                since: 1_797_588_240,
                finished,
            });
            if finished {
                let answer = registry.finish_suspension(id.clone()).await.unwrap();
                assert_eq!(answer, expected);
            } else {
                registry.begin_suspension(id.clone()).await.unwrap();
            }
            assert_eq!(suspension(&id).await, expected);
        }
        assert_eq!(suspension(&other).await, None);

        registry.end_suspension(id.clone()).await.unwrap();
        assert_eq!(suspension(&id).await, None);
    }

    #[tokio::test]
    async fn nothing_of_a_suspension_stays_without_its_environment() {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        let id = registry.create_environment("app", "1", "/w").await.unwrap();
        registry.begin_suspension(id.clone()).await.unwrap();

        let removed = registry.remove_environment(id.clone(), Vec::new()).await;
        assert!(removed.unwrap().is_some());
        let rows = registry.change(|transaction| {
            transaction.query_row("SELECT count(*) FROM suspension", [], |row| row.get(0))
        });
        let rows: Result<u32, ChangeError> = rows.await;
        assert_eq!(rows.unwrap(), 0);
        let gone = registry.begin_suspension(id).await;
        assert!(matches!(gone, Err(ChangeError::NoEnvironment)), "{gone:?}");
    }
}
