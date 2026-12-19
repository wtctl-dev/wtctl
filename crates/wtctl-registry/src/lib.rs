//! The durable record of wtctl: the database, the layout of what is in it, and
//! the one way to change it.
//!
//! Only the server uses this crate. The CLI asks the server instead, so that no
//! second process ever has the database open.

mod layout;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use tokio::task::{JoinError, spawn_blocking};

/// The open database.
#[derive(Debug)]
pub struct Registry {
    connection: Arc<Mutex<Connection>>,
    path: PathBuf,
    layout: u32,
}

#[derive(Debug, thiserror::Error)]
#[error("cannot use the database {}: {reason}", path.display())]
pub struct OpenError {
    pub path: PathBuf,
    pub reason: Reason,
}

/// Why the database cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum Reason {
    #[error(transparent)]
    File(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error(
        "a newer wtctl has changed its layout to version {found}, \
         and this one knows no version above {newest}"
    )]
    TooNew { found: u32, newest: u32 },
    #[error("opening it was cut short: {0}")]
    CutShort(#[from] JoinError),
}

/// Why a change was not made.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error("the change was cut short: {0}")]
    CutShort(#[from] JoinError),
}

impl Registry {
    /// Opens the database at `path`, or creates it, and brings its layout up to
    /// date.
    pub async fn open(path: PathBuf) -> Result<Self, OpenError> {
        let file = path.clone();
        let opened = spawn_blocking(move || open(&file, layout::STEPS))
            .await
            .unwrap_or_else(|error| Err(error.into()));
        match opened {
            Ok((connection, layout)) => Ok(Self {
                connection: Arc::new(Mutex::new(connection)),
                path,
                layout,
            }),
            Err(reason) => Err(OpenError { path, reason }),
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The version of the database's layout.
    #[must_use]
    pub fn layout(&self) -> u32 {
        self.layout
    }

    /// Runs `work` as one change. When this returns `Ok`, the change is safely on
    /// disk. When `work` fails, the database is as it was before.
    ///
    /// Changes run one after the other, so what `work` reads stays true until it
    /// ends.
    pub async fn change<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, ChangeError> {
        let connection = Arc::clone(&self.connection);
        let changed = spawn_blocking(move || {
            // A change that panicked has been undone, so the connection it
            // leaves behind is sound.
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            in_transaction(&mut connection, work)
        });
        Ok(changed.await??)
    }
}

/// Opens the database, and returns it with the version of its layout.
fn open(path: &Path, steps: &[&str]) -> Result<(Connection, u32), Reason> {
    // SQLite would create the file with a mode that lets others read it.
    wtctl_platform::create_private_file(path)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut connection = Connection::open_with_flags(path, flags)?;

    // This comes first, because setting the journal can write to the file.
    let found = layout::check(&connection, steps)?;

    connection.pragma_update(None, "journal_mode", "DELETE")?;
    // A transaction ends when its journal is deleted. At any lower level, a loss
    // of power could bring the journal back, and so undo the change.
    connection.pragma_update(None, "synchronous", "EXTRA")?;
    // On macOS, a plain sync leaves the data in the disk's own cache.
    connection.pragma_update(None, "fullfsync", true)?;
    connection.pragma_update(None, "foreign_keys", true)?;

    let layout = layout::update(&mut connection, found, steps)?;
    Ok((connection, layout))
}

/// Commits what `work` did, or undoes it if `work` fails.
fn in_transaction<T>(
    connection: &mut Connection,
    work: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = work(&transaction)?;
    transaction.commit()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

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

        drop(Registry::open(path.clone()).await.unwrap());
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let created = fs::read(&path).unwrap();

        let registry = Registry::open(path.clone()).await.unwrap();
        assert_eq!(registry.layout(), 1);
        assert_eq!(fs::read(&path).unwrap(), created);
    }

    #[tokio::test]
    async fn a_change_is_kept_whole_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");
        let registry = Registry::open(path.clone()).await.unwrap();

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
        let registry = Registry::open(path).await.unwrap();
        assert_eq!(names(&registry).await, ["kept"]);
    }
}
