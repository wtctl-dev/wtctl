//! The values that wtctl makes up for an environment.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;

use rusqlite::Connection;
use serde_json::{Value, json};
use snapbox::str;

use sandbox::Sandbox;

const TWO_PORTS: &str = "project: w8n3r6ty
namespaces:
  api: {path: api, variables: {PORT: {generate: port}}}
  web: {path: web, variables: {PORT: {generate: port, range: web}}}
";

/// A config whose only namespace has these variables.
fn config(variables: &str) -> String {
    format!("project: w8n3r6ty\nnamespaces: {{app: {{path: ., variables: {{{variables}}}}}}}\n")
}

impl Sandbox {
    /// Creates a repository with this config, which is not committed, so that
    /// the file itself is in force.
    fn project(&self, config: &str) -> PathBuf {
        let project = self.repository("app", "main");
        write(&project, config);
        project
    }

    fn data(&self, folder: &Path, args: &[&str]) -> Value {
        let output = self.wtctl_in(folder, &[args, &["--json"]].concat()).code(0);
        let mut answer: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
        answer["data"].take()
    }

    /// What `wtctl env` gives as the variable `name`.
    fn variable(&self, worktree: &Path, name: &str) -> Option<String> {
        let data = self.data(worktree, &["env"]);
        let variables = data["variables"].as_array().unwrap();
        let found = variables.iter().find(|v| v["name"] == name)?;
        Some(found["value"].as_str().unwrap().to_owned())
    }

    /// The port that a program gets in a namespace.
    fn port(&self, worktree: &Path, namespace: &str) -> u16 {
        let args = ["exec", "--namespace", namespace, "/bin/sh", "-c"];
        let output = self.wtctl_in(worktree, &[&args[..], &["echo $PORT"]].concat());
        let output = output.code(0).get_output().stdout.clone();
        String::from_utf8(output).unwrap().trim().parse().unwrap()
    }
}

fn write(project: &Path, config: &str) {
    fs::write(project.join("wtctl.yaml"), config).unwrap();
}

#[test]
fn every_app_in_every_worktree_has_a_port_of_its_own() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project(TWO_PORTS);
    sandbox.commit(&project);
    let linked = sandbox.path.join("linked");
    let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
    sandbox.git(&project, &args);
    for worktree in [&project, &linked] {
        sandbox.wtctl_in(worktree, &["attach"]).code(0);
    }

    let ports = || {
        [&project, &linked].map(|worktree| {
            let [api, web] = ["api", "web"].map(|name| sandbox.port(worktree, name));
            assert!((26000..30000).contains(&api), "{api}");
            assert!((20000..24000).contains(&web), "{web}");
            (api, web)
        })
    };
    let before = ports();
    assert_ne!(before[0].0, before[1].0);
    assert_ne!(before[0].1, before[1].1);

    sandbox.wtctl(&["server", "stop"]).code(0);
    server.exited();
    let _server = sandbox.serve(&[]);
    assert_eq!(ports(), before);
}

#[test]
fn a_port_follows_the_config() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&config("A: 1"));
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    // Two commands that are run at once make it only once.
    write(&project, &config("A: 1, PORT: {generate: port}"));
    let ports = thread::scope(|scope| {
        let env = || scope.spawn(|| sandbox.variable(&project, "PORT").unwrap());
        [env(), env()].map(|thread| thread.join().unwrap())
    });
    assert_eq!(ports[0], ports[1]);
    let port = Some(ports[0].clone());

    write(&project, &config("A: 2"));
    assert_eq!(sandbox.variable(&project, "PORT"), None);
    write(
        &project,
        &config("A: 2, PORT: {generate: port}, B: {generate: port}"),
    );
    assert_eq!(sandbox.variable(&project, "PORT"), port);

    write(&project, &config("PORT: {generate: port, range: web}"));
    let changed = sandbox.port(&project, "app");
    assert!((20000..24000).contains(&changed), "{changed}");
}

#[test]
fn attaching_again_makes_what_is_missing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&config("A: {generate: port}"));
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let before = sandbox.data(&project, &["status"]);
    assert_eq!(before["ports"].as_array().unwrap().len(), 1);

    write(&project, &config("B: {generate: port}, 1ST: 1"));
    let failed = sandbox.wtctl_in(&project, &["attach", "--json"]).code(1);
    let failed: Value = serde_json::from_slice(&failed.get_output().stdout).unwrap();
    assert_eq!(failed["error"]["code"], "config_invalid");
    assert_eq!(sandbox.data(&project, &["status"]), before);

    write(&project, &config("B: {generate: port}"));
    let attached = sandbox.data(&project, &["attach"]);
    assert_eq!(attached["created"], false);
    let after = sandbox.data(&project, &["status"]);
    assert_eq!(after["environment"], before["environment"]);
    // The first one stays, although nothing asks for it.
    assert_eq!(after["ports"][0], before["ports"][0]);
    assert_eq!(after["ports"][1]["name"], "B");

    sandbox.wtctl_in(&project, &["detach"]).code(0);
    let database = Connection::open(sandbox.database()).unwrap();
    let left = "SELECT count(*) FROM generated_value";
    let left: u32 = database.query_row(left, [], |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}

/// The old config stays in force, so its values have to stay too.
#[test]
fn a_config_that_cannot_be_recorded_replaces_nothing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&config("PORT: {generate: port}"));
    let other = config("PORT: {generate: port, range: web}");
    fs::write(project.join("other.yaml"), other).unwrap();
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let before = sandbox.data(&project, &["status"]);

    let folder = project.join(".wtctl");
    fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();
    let failed = sandbox.wtctl_in(&project, &["attach", "--config", "other.yaml"]);
    // Otherwise the folder could not be removed.
    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();

    failed.code(1);
    assert_eq!(sandbox.data(&project, &["status"]), before);
}

#[test]
fn without_a_free_port_nothing_is_attached() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&config("PORT: {generate: port}"));
    let database = Connection::open(sandbox.database()).unwrap();
    database
        .execute_batch(
            r#"INSERT INTO environment VALUES ('other', 'other', 'other');
             WITH RECURSIVE port (n) AS
             (SELECT 26000 UNION ALL SELECT n + 1 FROM port WHERE n < 29999)
             INSERT INTO generated_value
             SELECT 'other', 'app', 'P' || n, 'port', '{"range":"common"}', n FROM port;"#,
        )
        .unwrap();

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[no_free_port]: there is no port left to give, because all are taken or in use; run `wtctl detach` in the worktrees you no longer need

"#]]);
    assert!(!project.join(".wtctl").exists());
    let all = sandbox.data(&project, &["status", "--all"]);
    assert_eq!(all["unmatched"], json!([]));

    // A worktree that is attached does not go over to the other config.
    fs::write(project.join("without.yaml"), config("A: 1")).unwrap();
    let attach = ["attach", "--config", "without.yaml"];
    sandbox.wtctl_in(&project, &attach).code(0);
    sandbox
        .wtctl_in(&project, &["attach", "--default-config"])
        .code(1);
    assert_eq!(sandbox.variable(&project, "A").as_deref(), Some("1"));
}

#[test]
fn status_shows_the_ports() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(TWO_PORTS);
    assert_eq!(sandbox.data(&project, &["status"])["ports"], json!([]));
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    let human = str![[r#"
[DIR]/app (main) is attached to environment [..]
api.PORT has the port [..]
web.PORT has the port 2[..]

"#]];
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(human.clone());
    let [api, web] = ["api", "web"].map(|name| sandbox.port(&project, name));
    assert_eq!(
        sandbox.data(&project, &["status"])["ports"],
        json!([
            {"namespace": "api", "name": "PORT", "port": api},
            {"namespace": "web", "name": "PORT", "port": web},
        ])
    );

    // It needs no config.
    fs::remove_file(project.join("wtctl.yaml")).unwrap();
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(human);
}
