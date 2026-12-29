//! Suspending: what the commands say about an environment that is suspended, and which of them
//! start it again. Nothing runs here. The tests of Docker Compose stop real containers.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{Value, json};
use snapbox::cmd::cargo_bin;
use snapbox::str;

use sandbox::Sandbox;

const CONFIG: &str = "project: w8n3r6ty\nnamespace: app\nvariables: {LOG_LEVEL: debug, \
                      TOKEN: '${shell.WTCTL_TEST_MISSING}'}\n";

impl Sandbox {
    /// An attached worktree on the branch `main`, and one on `search` that is not attached.
    fn worktrees(&self) -> [PathBuf; 2] {
        let main = self.repository("app", "main");
        fs::write(main.join("wtctl.yaml"), CONFIG).unwrap();
        self.commit(&main);
        let search = self.path.join("search");
        let args = ["worktree", "add", "--quiet", search.to_str().unwrap()];
        self.git(&main, &args);
        self.wtctl_in(&main, &["attach"]).code(0);
        [main, search]
    }

    fn json(&self, directory: &Path, args: &[&str]) -> Value {
        let command = self.command(cargo_bin!("wtctl")).current_dir(directory);
        let output = command.args(args).arg("--json").output().unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// The error code of a command that fails.
    fn error(&self, directory: &Path, args: &[&str]) -> Value {
        self.json(directory, args)["error"]["code"].take()
    }

    fn suspended(&self, directory: &Path) -> Value {
        self.json(directory, &["status"])["data"]["suspended"].take()
    }

    fn change_database(&self, sql: &str) {
        let database = Connection::open(self.database()).unwrap();
        assert_ne!(database.execute(sql, []).unwrap(), 0);
    }

    /// Suspends every environment, as if something had been stopped in it on
    /// 2026-12-18T10:04:00Z.
    fn suspend_all(&self, is_finished: bool) {
        let finished = u8::from(is_finished);
        self.change_database(&format!(
            "INSERT INTO suspension SELECT id, 1797588240, {finished} FROM environment"
        ));
    }
}

#[test]
fn an_environment_with_nothing_to_stop_is_not_suspended() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [main, search] = sandbox.worktrees();
    // 2026-12-18T10:04:00Z
    sandbox.change_database("UPDATE environment SET last_used = 1797588240");

    let said = "environment [..] of [DIR]/app has nothing to stop\n";
    for (directory, args) in [
        (&main, ["suspend"].as_slice()),
        (&search, &["suspend", "main"]),
        (&search, &["suspend", "--others"]),
    ] {
        let suspend = sandbox.wtctl_in(directory, args);
        suspend.code(0).stdout_eq(said).stderr_eq("");
    }
    sandbox
        .wtctl_in(&main, &["suspend", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environments":[{"worktree":"[DIR]/app","environment":"[..]","suspended":null,"resources":[]}]}}

"#]]);
    // To suspend an environment is no use of it.
    let all = sandbox.json(&search, &["status", "--all"]);
    let worktree = &all["data"]["worktrees"][0];
    assert_eq!(worktree["last_used"], "2026-12-18T10:04:00Z");
    assert_eq!(worktree["suspended"], Value::Null);
}

#[test]
fn there_is_no_environment_to_suspend() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [main, search] = sandbox.worktrees();
    assert_eq!(sandbox.error(&search, &["suspend"]), "not_attached");
    assert_eq!(sandbox.error(&main, &["suspend", "search"]), "not_attached");
    let unknown = sandbox.error(&main, &["suspend", "unknown"]);
    assert_eq!(unknown, "branch_not_found");
    sandbox
        .wtctl_in(&main, &["suspend", "--others"])
        .code(0)
        .stdout_eq("no other worktree has an environment\n");
}

#[test]
fn every_list_shows_a_suspension() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [main, search] = sandbox.worktrees();
    sandbox.suspend_all(true);
    sandbox.wtctl_in(&search, &["attach"]).code(0);

    let suspension = json!({"since": "2026-12-18T10:04:00Z", "finished": true});
    assert_eq!(sandbox.suspended(&main), suspension);
    let all = sandbox.json(&main, &["status", "--all"]);
    let both = &all["data"]["worktrees"];
    assert_eq!(both[0]["suspended"], suspension);
    assert_eq!(both[1]["suspended"], Value::Null);
    let listed = sandbox.json(&main, &["server", "environments"]);
    let listed = listed["data"]["environments"].as_array().unwrap();
    let suspended: Vec<_> = listed.iter().map(|it| it["suspended"].clone()).collect();
    assert_eq!(suspended, [suspension.clone(), Value::Null]);

    let recently = "UPDATE suspension SET since = unixepoch() - 2 * 3600 - 60";
    sandbox.change_database(recently);
    sandbox
        .wtctl_in(&main, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]
it was suspended 2 hours ago, and keeps its data; `wtctl attach`, `exec`, `shell` and `rotate` start it again

"#]]);
    sandbox
        .wtctl_in(&main, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE[..]  BRANCH  ENVIRONMENT  LAST USED               SUSPENDED
* [DIR]/app[..]  main    [..]     less than a minute ago  2 hours ago
  [DIR]/search[..]  search  [..]     less than a minute ago  -

"#]]);
    sandbox
        .wtctl_in(&main, &["server", "environments"])
        .code(0)
        .stdout_eq(str![[r#"
  PROJECT   ENVIRONMENT  LAST USED               SUSPENDED    LAST KNOWN PATH
  w8n3r6ty  [..]     less than a minute ago  2 hours ago  [DIR]/app
  w8n3r6ty  [..]     less than a minute ago  -            [DIR]/search

remove one with: wtctl cleanup <id>

"#]]);

    // The folder is gone, and nobody can look into it.
    fs::remove_dir_all(main.join(".wtctl")).unwrap();
    let all = sandbox.json(&search, &["status", "--all"]);
    assert_eq!(all["data"]["unmatched"][0]["suspended"]["finished"], true);
    sandbox
        .wtctl_in(&search, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE[..]  BRANCH  ENVIRONMENT   LAST USED
  [DIR]/app[..]  main    not attached  -
* [DIR]/search[..]  search  [..]      less than a minute ago

no worktree here has these environments:
  ENVIRONMENT  LAST USED               SUSPENDED    LAST KNOWN PATH
  [..]     less than a minute ago  2 hours ago  [DIR]/app

"#]]);

    sandbox.change_database("UPDATE suspension SET is_finished = 0");
    sandbox
        .wtctl_in(&search, &["server", "environments"])
        .code(0)
        .stdout_eq(str![[r#"
  PROJECT   ENVIRONMENT  LAST USED               SUSPENDED                LAST KNOWN PATH
  w8n3r6ty  [..]     less than a minute ago  2 hours ago, unfinished  [DIR]/app
  w8n3r6ty  [..]     less than a minute ago  -                        [DIR]/search

remove one with: wtctl cleanup <id>

"#]]);
}

#[test]
fn an_unfinished_suspension_names_both_ways_out() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [main, _] = sandbox.worktrees();
    sandbox.suspend_all(false);
    assert_eq!(sandbox.suspended(&main)["finished"], false);
    sandbox.change_database("UPDATE suspension SET since = unixepoch() - 2 * 3600 - 60");
    sandbox
        .wtctl_in(&main, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]
it was suspended 2 hours ago, but any part of it can still run; `wtctl attach`, `exec`, `shell` and `rotate` start all of it again, and `wtctl suspend` stops the rest

"#]]);
}

#[test]
fn env_warns_and_changes_nothing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [main, _] = sandbox.worktrees();
    let before = sandbox.json(&main, &["env"]);
    sandbox.suspend_all(true);

    let after = sandbox.json(&main, &["env"]);
    assert_eq!(after["data"]["variables"], before["data"]["variables"]);
    let names = |document: &Value| {
        let warnings = document["data"]["warnings"].as_array().unwrap().iter();
        warnings.map(|it| it["name"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&before), ["TOKEN"]);
    assert_eq!(names(&after), ["TOKEN", "environment"]);
    sandbox
        .wtctl_in(&main, &["env"])
        .code(0)
        .stderr_eq(str![[r#"
warning: app.TOKEN is not set, because the shell has no variable WTCTL_TEST_MISSING
warning: the environment is suspended, so nothing may answer at the addresses in these variables; run `wtctl attach` to start it again

"#]]);
    assert_eq!(sandbox.suspended(&main)["finished"], true);
}

#[test]
fn exec_and_attach_end_a_suspension() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [main, _] = sandbox.worktrees();
    let print = ["exec", "/bin/sh", "-c", "echo $LOG_LEVEL"];
    for is_finished in [true, false] {
        sandbox.suspend_all(is_finished);
        sandbox
            .wtctl_in(&main, &print)
            .code(0)
            .stdout_eq("debug\n")
            .stderr_eq(str![[r#"
environment [..] is suspended; starting it again
warning: app.TOKEN is not set, because the shell has no variable WTCTL_TEST_MISSING

"#]]);
        assert_eq!(sandbox.suspended(&main), Value::Null);
    }
    sandbox.suspend_all(true);
    // Nothing is started for a command that cannot be run.
    let unknown = ["exec", "--namespace", "unknown", "true"];
    let failed = sandbox.wtctl_in(&main, &unknown).code(1);
    failed.stderr_eq("error[namespace_not_found]: [..]\n");
    assert_eq!(sandbox.suspended(&main)["finished"], true);

    sandbox.wtctl_in(&main, &["attach"]).code(0);
    assert_eq!(sandbox.suspended(&main), Value::Null);

    // Nothing of a suspension keeps an environment from being removed.
    sandbox.suspend_all(true);
    let detach = sandbox.wtctl_in(&main, &["detach", "--yes"]);
    detach.code(0).stderr_eq("");
    let locks = fs::read_dir(sandbox.path.join("state/wtctl/locks")).unwrap();
    assert_eq!(locks.count(), 0);
}
