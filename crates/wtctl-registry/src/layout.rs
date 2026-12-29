use rusqlite::Connection;
use rusqlite_migration::{M, Migrations, SchemaVersion};

use crate::Reason;

/// The SQL that takes the layout from each version to the next, one file for each
/// step. The first one makes version 1 out of an empty database.
///
/// SQLite keeps the version in the header of the file, as `user_version`. It is 0
/// in a new database.
///
/// Steps are only ever added. A step that was released is never edited, because
/// somebody's database has already run it.
pub(crate) const STEPS: &[M<'_>] = &[
    M::up(include_str!("../migrations/0001_create_environment.sql")),
    M::up(include_str!(
        "../migrations/0002_create_generated_value.sql"
    )),
    M::up(include_str!(
        "../migrations/0003_add_last_known_path_and_last_used.sql"
    )),
    M::up(include_str!("../migrations/0004_add_sealed_values.sql")),
    M::up(include_str!("../migrations/0005_create_vault_value.sql")),
    M::up(include_str!("../migrations/0006_create_vault_override.sql")),
    M::up(include_str!("../migrations/0007_create_resource.sql")),
    M::up(include_str!("../migrations/0008_add_variant.sql")),
    M::up(include_str!("../migrations/0009_create_finished_hooks.sql")),
    M::up(include_str!("../migrations/0010_create_suspension.sql")),
];

/// Returns the version of the layout, unless `steps` do not reach that far.
pub(crate) fn check(connection: &Connection, steps: &[M<'_>]) -> Result<usize, Reason> {
    match Migrations::from_slice(steps).current_version(connection)? {
        SchemaVersion::Outside(found) => Err(Reason::TooNew {
            found: found.get(),
            newest: steps.len(),
        }),
        version => Ok(version.into()),
    }
}

/// Runs the steps that a database of version `found` is missing, and returns
/// the version it has then.
pub(crate) fn update(
    connection: &mut Connection,
    found: usize,
    steps: &[M<'_>],
) -> Result<usize, Reason> {
    let migrations = Migrations::from_slice(steps);
    // One at a time, because `to_latest` would undo all of them when one fails.
    for version in found + 1..=steps.len() {
        migrations.to_version(connection, version)?;
    }
    Ok(steps.len())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::open;

    const CREATE: M<'_> = M::up("CREATE TABLE item (name TEXT)");
    const FILL: M<'_> = M::up("INSERT INTO item VALUES ('first')");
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

        let (connection, layout) = open(&path, &[CREATE, FILL, M::up(RENAME)]).unwrap();
        assert_eq!((layout, names(&connection).as_str()), (3, "first, renamed"));
    }

    #[test]
    fn a_step_that_fails_is_undone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wtctl.db");
        let fails_late = format!("{RENAME}; INSERT INTO nowhere VALUES (1)");

        let failed = open(&path, &[CREATE, FILL, M::up(&fails_late)]);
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
