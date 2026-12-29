//! The durable record of wtctl: the database, the layout of what is in it, the one
//! way to change it, and the vault for what is secret in it.
//!
//! Only the server uses this crate. The CLI asks the server instead, so that no
//! second process ever has the database open.

mod environment;
mod generated_value;
mod hooks;
mod layout;
mod renewal;
mod resource;
mod suspension;
#[cfg(test)]
mod testing;
mod vault;
mod vault_value;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use rusqlite_migration::M;
use tokio::sync::Mutex;
use tokio::task::{JoinError, spawn_blocking};
use tokio::time::timeout;

pub use generated_value::MadeValues;
pub use resource::RecordedResource;
pub use vault::{KeyError, KeyProblem, SealError};
use vault::{KeyOrigin, Vault};

/// How long a change waits for those before it, and then for another program that
/// has the database locked, which it can do once to begin and once to commit.
/// Together, they are shorter than the 5 seconds a caller waits for its answer. A
/// change made later would be one that nobody knows of.
const TURN_LIMIT: Duration = Duration::from_secs(2);
const LOCK_LIMIT: Duration = Duration::from_secs(1);

/// The open database.
#[derive(Debug)]
pub struct Registry {
    connection: Arc<Mutex<Connection>>,
    path: PathBuf,
    layout: usize,
    vault: Arc<Vault>,
    key_origin: KeyOrigin,
}

/// Where the registry is kept.
#[derive(Debug, Clone)]
pub struct Files {
    pub database: PathBuf,
    /// The key that its secret values are encrypted with.
    pub key: PathBuf,
}

/// Why the registry cannot be opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error("cannot use the database {}: {reason}", path.display())]
    Database { path: PathBuf, reason: Reason },
    #[error("opening the database was cut short: {0}")]
    CutShort(#[from] JoinError),
}

/// Why the database cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum Reason {
    #[error(transparent)]
    File(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error("its layout cannot be brought up to date: {0}")]
    Layout(rusqlite_migration::Error),
    #[error(
        "a newer wtctl has changed its layout to version {found}, \
         and this one knows no version above {newest}"
    )]
    TooNew { found: usize, newest: usize },
}

impl From<rusqlite_migration::Error> for Reason {
    fn from(error: rusqlite_migration::Error) -> Self {
        match error {
            // What SQLite says is enough. The other text would add the SQL.
            rusqlite_migration::Error::RusqliteError { err, .. } => Self::Database(err),
            error => Self::Layout(error),
        }
    }
}

/// Why a change was not made.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error("the change was cut short: {0}")]
    CutShort(#[from] JoinError),
    #[error("the changes before it took more than {} seconds", TURN_LIMIT.as_secs())]
    NoTurn,
    #[error("the system gave no random bytes: {0}")]
    NoRandomBytes(#[from] getrandom::Error),
    #[error("every port is taken or in use")]
    NoFreePort,
    #[error("there is no such environment")]
    NoEnvironment,
    #[error("the environment has a resource that the caller did not name")]
    HasResources,
    #[error("cannot encrypt a value: {0}")]
    NotSealed(#[from] SealError),
}

impl Registry {
    /// Opens the database, or creates it, and brings its layout up to date. The key
    /// is made too when there is none.
    pub async fn open(files: Files) -> Result<Self, OpenError> {
        let Files { database, key } = files;
        let path = database.clone();
        let opened = spawn_blocking(move || {
            // The key comes first, so that nothing is changed when it cannot be used.
            let (vault, key_origin) = Vault::load(&key)?;
            let (connection, layout) =
                open(&database, layout::STEPS).map_err(|reason| OpenError::Database {
                    path: database,
                    reason,
                })?;
            Ok(Self {
                connection: Arc::new(Mutex::new(connection)),
                path,
                layout,
                vault: Arc::new(vault),
                key_origin,
            })
        });
        opened.await?
    }

    /// Whether the key was made when the registry was opened. A secret from before
    /// cannot be decrypted then.
    #[must_use]
    pub fn has_new_key(&self) -> bool {
        self.key_origin == KeyOrigin::Made
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The version of the database's layout.
    #[must_use]
    pub fn layout(&self) -> usize {
        self.layout
    }

    /// Runs `work` as one change. When this returns `Ok`, the change is safely on
    /// disk. When `work` fails, the database is as it was before.
    ///
    /// Changes run one after the other, so what `work` reads stays true until it
    /// ends.
    pub async fn change<T, E>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, E> + Send + 'static,
    ) -> Result<T, ChangeError>
    where
        T: Send + 'static,
        E: Into<ChangeError> + 'static,
    {
        // It waits here, and not on a blocking thread, because the server cannot
        // exit before every blocking thread has ended.
        let turn = Arc::clone(&self.connection).lock_owned();
        let mut connection = timeout(TURN_LIMIT, turn)
            .await
            .map_err(|_| ChangeError::NoTurn)?;
        let changed = spawn_blocking(move || in_transaction(&mut connection, work));
        changed.await?
    }
}

/// Opens the database, and returns it with the version of its layout.
fn open(path: &Path, steps: &[M<'_>]) -> Result<(Connection, usize), Reason> {
    // SQLite would create the file with a mode that lets others read it.
    wtctl_platform::create_private_file(path)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut connection = Connection::open_with_flags(path, flags)?;
    // A change that reads first could otherwise find the database locked when it
    // begins to write.
    connection.set_transaction_behavior(TransactionBehavior::Immediate);

    // This comes first, because setting the journal can write to the file.
    let found = layout::check(&connection, steps)?;

    connection.pragma_update(None, "journal_mode", "DELETE")?;
    // A transaction ends when its journal is deleted. At any lower level, a loss
    // of power could bring the journal back, and so undo the change.
    connection.pragma_update(None, "synchronous", "EXTRA")?;
    // On macOS, a plain sync leaves the data in the disk's own cache.
    connection.pragma_update(None, "fullfsync", true)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    // Otherwise a secret that was removed stays in the file until its place is used
    // again, and the key still opens it.
    connection.pragma_update(None, "secure_delete", true)?;

    let layout = layout::update(&mut connection, found, steps)?;
    // Only now, because a server that starts can wait longer than a caller.
    connection.busy_timeout(LOCK_LIMIT)?;
    Ok((connection, layout))
}

/// Commits what `work` did, or undoes it if `work` fails.
fn in_transaction<T, E: Into<ChangeError>>(
    connection: &mut Connection,
    work: impl FnOnce(&Transaction<'_>) -> Result<T, E>,
) -> Result<T, ChangeError> {
    let transaction = connection.transaction()?;
    let result = work(&transaction).map_err(Into::into)?;
    transaction.commit()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    use tokio::task::JoinSet;

    use super::*;

    async fn names(registry: &Registry) -> Vec<String> {
        registry
            .change(|transaction| {
                transaction
                    .prepare("SELECT name FROM item ORDER BY name")?
                    .query_map([], |row| row.get(0))?
                    .collect()
            })
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_database_is_created_once_and_closed_to_others() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");

        drop(testing::open(dir.path()).await);
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let created = fs::read(&path).unwrap();

        let registry = testing::open(dir.path()).await;
        assert_eq!(registry.layout(), 10);
        assert_eq!(fs::read(&path).unwrap(), created);
    }

    /// Callers give up after 5 seconds. A change made after that would be one
    /// that nobody knows of.
    async fn changes_fail_in_time_while_another_program_has(lock: &str) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");
        let registry = Arc::new(testing::open(dir.path()).await);
        let other = Connection::open(path).unwrap();
        other.execute_batch(lock).unwrap();

        let start = Instant::now();
        let mut changes = JoinSet::new();
        for attempt in 0..8 {
            let registry = Arc::clone(&registry);
            changes.spawn(async move {
                let attempt = attempt.to_string();
                registry.create_environment("app", &attempt, "/w").await
            });
        }
        while let Some(change) = changes.join_next().await {
            assert!(change.unwrap().is_err());
        }
        assert!(start.elapsed() < Duration::from_millis(3500));

        other.execute_batch("ROLLBACK").unwrap();
        let recorded = registry.environments(Some("app".to_owned())).await.unwrap();
        assert!(recorded.is_empty(), "{recorded:?}");
    }

    #[tokio::test]
    async fn a_change_that_cannot_begin_fails_in_time() {
        changes_fail_in_time_while_another_program_has("BEGIN EXCLUSIVE").await;
    }

    #[tokio::test]
    async fn a_change_that_cannot_be_committed_fails_in_time() {
        let reading = "BEGIN; SELECT * FROM environment";
        changes_fail_in_time_while_another_program_has(reading).await;
    }

    #[tokio::test]
    async fn a_change_is_kept_whole_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let registry = testing::open(dir.path()).await;

        registry
            .change(|transaction| {
                transaction.execute_batch(
                    "CREATE TABLE item (name TEXT UNIQUE); INSERT INTO item VALUES ('kept');",
                )
            })
            .await
            .unwrap();
        let failed = registry
            .change(|transaction| {
                transaction.execute("INSERT INTO item VALUES ('lost')", [])?;
                transaction.execute("INSERT INTO item VALUES ('kept')", [])
            })
            .await;
        assert!(matches!(failed, Err(ChangeError::Database(_))));
        assert_eq!(names(&registry).await, ["kept"]);

        drop(registry);
        let registry = testing::open(dir.path()).await;
        assert_eq!(names(&registry).await, ["kept"]);
    }
}
