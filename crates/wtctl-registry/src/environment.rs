use rusqlite::{OptionalExtension, Transaction};
use wtctl_model::Id;

use crate::generated_value::Values;
use crate::{ChangeError, Registry};

/// The environments of every project.
impl Registry {
    /// Records a new environment of `project`, and returns the ID it made up.
    /// For an `attempt` it has seen before, it returns the ID it gave then.
    pub async fn create_environment(
        &self,
        project: &str,
        attempt: &str,
    ) -> Result<String, ChangeError> {
        loop {
            let mut bytes = [0; 8];
            getrandom::fill(&mut bytes)?;
            let id = Id::from_random(bytes).to_string();
            let (project, attempt) = (project.to_owned(), attempt.to_owned());

            let recorded = self
                .change(move |transaction| {
                    transaction.execute(
                        "INSERT INTO environment (id, project, attempt) VALUES (?1, ?2, ?3)
                         ON CONFLICT DO NOTHING",
                        [&id, &project, &attempt],
                    )?;
                    transaction
                        .query_row(
                            "SELECT id FROM environment WHERE attempt = ?1",
                            [&attempt],
                            |row| row.get(0),
                        )
                        .optional()
                })
                .await?;
            // There is none when another environment has the ID already.
            if let Some(id) = recorded {
                return Ok(id);
            }
        }
    }

    pub async fn has_environment(&self, id: String) -> Result<bool, ChangeError> {
        self.change(move |transaction| exists(transaction, &id))
            .await
    }

    /// The IDs of the environments of `project`.
    pub async fn environments(&self, project: String) -> Result<Vec<String>, ChangeError> {
        self.change(move |transaction| {
            transaction
                .prepare("SELECT id FROM environment WHERE project = ?1 ORDER BY id")?
                .query_map([project], |row| row.get(0))?
                .collect()
        })
        .await
    }

    /// Removes the environment and all that it has, if it is there.
    pub async fn remove_environment(&self, id: String) -> Result<(), ChangeError> {
        self.change(move |transaction| {
            Values::new(transaction, &id).destroy_all()?;
            transaction.execute("DELETE FROM environment WHERE id = ?1", [id])?;
            Ok::<_, ChangeError>(())
        })
        .await
    }
}

pub(crate) fn exists(transaction: &Transaction<'_>, id: &str) -> rusqlite::Result<bool> {
    transaction
        .prepare("SELECT 1 FROM environment WHERE id = ?1")?
        .exists([id])
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn registry() -> (tempfile::TempDir, Registry) {
        let dir = tempfile::tempdir().unwrap();
        let registry = Registry::open(dir.path().join("wtctl.db")).await.unwrap();
        (dir, registry)
    }

    #[tokio::test]
    async fn the_same_attempt_gives_the_same_environment() {
        let (_dir, registry) = registry().await;
        let first = registry.create_environment("app", "1").await.unwrap();
        let again = registry.create_environment("app", "1").await.unwrap();
        let other = registry.create_environment("app", "2").await.unwrap();

        assert_eq!(first, again);
        assert_ne!(first, other);
        let recorded = registry.environments("app".to_owned()).await.unwrap();
        assert_eq!(recorded.len(), 2);
    }

    #[tokio::test]
    async fn only_the_named_environment_is_removed_and_twice_is_fine() {
        let (_dir, registry) = registry().await;
        let kept = registry.create_environment("app", "1").await.unwrap();
        let removed = registry.create_environment("app", "2").await.unwrap();

        for _ in 0..2 {
            registry.remove_environment(removed.clone()).await.unwrap();
            assert!(!registry.has_environment(removed.clone()).await.unwrap());
        }
        assert!(registry.has_environment(kept).await.unwrap());
    }

    #[tokio::test]
    async fn a_project_has_only_its_own_environments() {
        let (_dir, registry) = registry().await;
        let own = registry.create_environment("app", "1").await.unwrap();
        registry.create_environment("other", "2").await.unwrap();

        let listed = registry.environments("app".to_owned()).await.unwrap();
        assert_eq!(listed, [own]);
    }
}
