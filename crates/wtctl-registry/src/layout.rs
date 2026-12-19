use rusqlite::Connection;

use crate::{Reason, in_transaction};

/// The SQL that takes the layout from each version to the next. The first step
/// makes version 1 out of an empty file.
///
/// Steps are only ever added. A step that was released is never edited, because
/// somebody's database has already run it.
pub(crate) const STEPS: &[&str] = &[
    // There is nothing to record yet.
    "",
];

/// SQLite keeps this number in the header of the file for the application. It
/// is 0 in a new database.
const VERSION: &str = "user_version";

/// Returns the version of the layout, unless `steps` do not reach that far.
pub(crate) fn check(connection: &Connection, steps: &[&str]) -> Result<u32, Reason> {
    let found = connection.pragma_query_value(None, VERSION, |row| row.get(0))?;
    let newest = numbered(steps).map(|(version, _)| version).last();
    let newest = newest.unwrap_or_default();
    if found > newest {
        return Err(Reason::TooNew { found, newest });
    }
    Ok(found)
}

/// Runs the steps that a database of version `found` is missing, and returns
/// the version it has then.
pub(crate) fn update(
    connection: &mut Connection,
    found: u32,
    steps: &[&str],
) -> rusqlite::Result<u32> {
    let mut reached = found;
    for (version, step) in numbered(steps).filter(|(version, _)| *version > found) {
        in_transaction(connection, |transaction| {
            transaction.execute_batch(step)?;
            transaction.pragma_update(None, VERSION, version)
        })?;
        reached = version;
    }
    Ok(reached)
}

/// Each step with the version it leads to.
fn numbered<'a>(steps: &'a [&'a str]) -> impl Iterator<Item = (u32, &'a str)> {
    (1..).zip(steps.iter().copied())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::open;

    const CREATE: &str = "CREATE TABLE item (name TEXT)";
    const FILL: &str = "INSERT INTO item VALUES ('first')";
    const RENAME: &str = "UPDATE item SET name = name || ', renamed'";

    fn names(connection: &Connection) -> String {
        connection
            .query_row("SELECT group_concat(name) FROM item", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn only_the_missing_steps_run_and_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");

        let (connection, layout) = open(&path, &[CREATE, FILL]).unwrap();
        assert_eq!((layout, names(&connection).as_str()), (2, "first"));
        drop(connection);

        let (connection, layout) = open(&path, &[CREATE, FILL, RENAME]).unwrap();
        assert_eq!((layout, names(&connection).as_str()), (3, "first, renamed"));
    }

    #[test]
    fn a_step_that_fails_is_undone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");
        let fails_late = format!("{RENAME}; INSERT INTO nowhere VALUES (1)");

        let failed = open(&path, &[CREATE, FILL, &fails_late]);
        assert!(matches!(failed, Err(Reason::Database(_))));

        // It opens as version 2, so the steps before the failure were kept.
        let (connection, layout) = open(&path, &[CREATE, FILL]).unwrap();
        assert_eq!((layout, names(&connection).as_str()), (2, "first"));
    }

    #[test]
    fn a_newer_layout_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");
        drop(open(&path, &[CREATE, FILL]).unwrap());
        let before = fs::read(&path).unwrap();

        let refused = open(&path, &[CREATE]);
        assert!(matches!(
            refused,
            Err(Reason::TooNew {
                found: 2,
                newest: 1
            })
        ));
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
