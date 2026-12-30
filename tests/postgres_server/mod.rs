//! What a project has on the Postgres server that `psql` reaches.

use std::path::PathBuf;

use snapbox::cmd::Command;
use wtctl_model::Id;

/// The databases and roles of a project that is made for one test. They go with it, also when
/// the test fails.
pub(crate) struct OnTheServer {
    pub(crate) project: Id,
}

impl OnTheServer {
    /// No other test has the same project, so all that has its ID belongs to this one.
    pub(crate) fn new() -> Self {
        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        Self {
            project: Id::from_random(random),
        }
    }

    /// The databases of the project, and those that its roles own.
    pub(crate) fn databases(&self) -> Vec<String> {
        admin(&format!(
            "SELECT datname FROM pg_database JOIN pg_roles r ON datdba = r.oid \
             WHERE rolname LIKE '%{0}%' OR datname LIKE '%{0}%' ORDER BY 1",
            self.project
        ))
    }

    pub(crate) fn roles(&self) -> Vec<String> {
        admin(&format!(
            "SELECT rolname FROM pg_roles WHERE rolname LIKE '%{}%' ORDER BY 1",
            self.project
        ))
    }

    pub(crate) fn assert_nothing_is_left(&self) {
        assert_eq!(self.databases(), [""; 0]);
        assert_eq!(self.roles(), [""; 0]);
    }
}

impl Drop for OnTheServer {
    fn drop(&mut self) {
        for database in self.databases() {
            admin(&format!("DROP DATABASE \"{database}\" WITH (FORCE)"));
        }
        for role in self.roles() {
            admin(&format!("DROP ROLE \"{role}\""));
        }
    }
}

pub(crate) fn real_psql() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    let mut found = std::env::split_paths(&path).map(|folder| folder.join("psql"));
    let found = found.find(|program| program.is_file());
    found.expect("psql is installed")
}

/// Runs a statement as the user of the tests, and returns the lines of its result.
pub(crate) fn admin(sql: &str) -> Vec<String> {
    let output = Command::new(real_psql())
        .args(["-XqAtw", "-d", "postgres", "-c", sql])
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{sql}\n{error}");
    let output = String::from_utf8(output.stdout).unwrap();
    output.lines().map(str::to_owned).collect()
}
