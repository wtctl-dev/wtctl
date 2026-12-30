//! The values that wtctl makes up for an environment.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs::{self, Permissions};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;

use rusqlite::Connection;
use serde_json::{Value, json};
use snapbox::str;

use sandbox::{Sandbox, Server};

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

    /// Creates a repository with this config and a second worktree of it, and
    /// attaches both.
    fn two_worktrees(&self, config: &str) -> [PathBuf; 2] {
        let project = self.project(config);
        self.commit(&project);
        let linked = self.path.join("linked");
        let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
        self.git(&project, &args);
        for worktree in [&project, &linked] {
            self.wtctl_in(worktree, &["attach"]).code(0);
        }
        [project, linked]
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

/// Uses a port, as another program would, so that it is not given again.
fn listen(port: u16) -> TcpListener {
    TcpListener::bind(("127.0.0.1", port)).unwrap()
}

fn write(project: &Path, config: &str) {
    fs::write(project.join("wtctl.yaml"), config).unwrap();
}

#[test]
fn every_app_in_every_worktree_has_a_port_of_its_own() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let [project, linked] = sandbox.two_worktrees(TWO_PORTS);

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
fn every_worktree_has_a_text_of_its_own() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let [project, linked] = sandbox.two_worktrees(&config("KEY: {generate: text}"));

    let texts = || [&project, &linked].map(|it| sandbox.variable(it, "KEY").unwrap());
    let before = texts();
    assert_ne!(before[0], before[1]);
    assert_eq!(before.each_ref().map(String::len), [32, 32]);

    // This is the length it has anyway.
    write(&project, &config("KEY: {generate: text, length: 32}"));
    assert_eq!(texts(), before);
    // It is not a port.
    assert_eq!(sandbox.data(&project, &["status"])["ports"], json!([]));
}

#[test]
fn a_secret_stays_until_its_key_is_lost() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let secret = "KEY: {generate: text, secret: true}, COOKIE: 'v1:${KEY}', PORT: {generate: port}";
    let project = sandbox.project(&config(secret));
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let values = || {
        let args = ["exec", "/bin/sh", "-c", "echo $KEY $COOKIE $PORT"];
        let output = sandbox.wtctl_in(&project, &args).code(0);
        let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
        let [key, cookie, port] = printed.split_whitespace().collect::<Vec<_>>()[..] else {
            panic!("{printed}");
        };
        assert_eq!((key.len(), cookie), (32, format!("v1:{key}").as_str()));
        (key.to_owned(), port.to_owned())
    };
    let restart = |server: Server, before: &dyn Fn()| {
        sandbox.wtctl(&["server", "stop"]).code(0);
        server.exited();
        before();
        sandbox.serve(&[])
    };

    let made = values();
    let server = restart(server, &|| {});
    assert_eq!(values(), made);

    let _server = restart(server, &|| fs::remove_file(sandbox.key()).unwrap());
    let again = values();
    assert_ne!(again.0, made.0);
    assert_eq!(again.1, made.1);
    assert_eq!(values(), again);

    // Nobody but the app needs to see it, but it is still there.
    write(&project, &config("A: 1"));
    let status = sandbox.data(&project, &["status"]);
    let names: Vec<_> = status["leftovers"].as_array().unwrap().iter().collect();
    assert_eq!(names.len(), 2, "{status}");
    assert_eq!(
        names[0],
        &json!({"namespace": "app", "variant": null, "name": "KEY"})
    );
    assert!(!status.to_string().contains(&again.0));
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
    assert_eq!(
        sandbox.data(&project, &["status"])["ports"],
        before["ports"]
    );

    write(&project, &config("B: {generate: port}"));
    let attached = sandbox.data(&project, &["attach"]);
    assert_eq!(attached["created"], false);
    let after = sandbox.data(&project, &["status"]);
    assert_eq!(after["environment"], before["environment"]);
    // The first one stays, although nothing asks for it.
    assert_eq!(after["ports"][0], before["ports"][0]);
    assert_eq!(after["ports"][1]["name"], "B");

    sandbox.wtctl_in(&project, &["detach", "--yes"]).code(0);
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

    let folder = project.join(".wtctl/local");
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
            r#"INSERT INTO environment (id, project, attempt) VALUES ('other', 'other', 'other');
             WITH RECURSIVE port (n) AS
             (SELECT 26000 UNION ALL SELECT n + 1 FROM port WHERE n < 29999)
             INSERT INTO generated_value
             (environment, namespace, name, kind, options, value)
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
            {"namespace": "api", "variant": null, "name": "PORT", "port": api},
            {"namespace": "web", "variant": null, "name": "PORT", "port": web},
        ])
    );

    // It needs no config.
    fs::remove_file(project.join("wtctl.yaml")).unwrap();
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(human);
}

#[test]
fn rotate_works_on_the_root_namespace() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(
        "project: w8n3r6ty
namespaces:
  root: {path: ., variables: {PORT: {generate: port}, OTHER: {generate: port}}}
  web: {path: web, variables: {PORT: {generate: port}}}
",
    );
    let web_folder = project.join("web");
    fs::create_dir(&web_folder).unwrap();
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let ports = || ["root", "web"].map(|name| sandbox.port(&project, name));
    let first = ports();
    let _used = first.map(listen);

    sandbox
        .wtctl_in(&project, &["rotate"])
        .code(0)
        .stdout_eq(str![[r#"
rotated in environment [..]: root.OTHER, root.PORT
running programs keep the old values until they are started again

"#]]);
    let second = ports();
    assert_ne!(second[0], first[0]);
    assert_eq!(second[1], first[1]);
    let _used = listen(second[0]);

    sandbox
        .wtctl_in(&project, &["rotate", "PORT"])
        .code(0)
        .stdout_eq(str![[r#"
rotated in environment [..]: root.PORT
running programs keep the old values until they are started again

"#]]);
    let third = ports();
    assert_ne!(third[0], second[0]);
    assert_eq!(third[1], second[1]);

    for args in [&["rotate"][..], &["rotate", "PORT"]] {
        let failed = sandbox.wtctl_in(&web_folder, args).code(1);
        failed.stderr_eq("error[namespace_required]: [..]\n");
    }
    assert_eq!(ports(), third);
}

#[test]
fn rotate_all_gives_one_worktree_other_ports() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    // It needs no root namespace.
    let [project, linked] = sandbox.two_worktrees(TWO_PORTS);
    let ports = |worktree| ["api", "web"].map(|name| sandbox.port(worktree, name));
    let [before, of_linked] = [ports(&project), ports(&linked)];
    let _used = before.map(listen);

    sandbox
        .wtctl_in(&project, &["rotate", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
rotated in environment [..]: api.PORT, web.PORT
running programs keep the old values until they are started again

"#]]);
    let after = ports(&project);
    assert_ne!(after[0], before[0]);
    assert_ne!(after[1], before[1]);
    assert_eq!(ports(&linked), of_linked);
}

#[test]
fn rotate_can_replace_a_part() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(TWO_PORTS);
    let api_folder = project.join("api");
    fs::create_dir(&api_folder).unwrap();
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let ports = || ["api", "web"].map(|name| sandbox.port(&project, name));
    let first = ports();
    let _used = first.map(listen);

    sandbox
        .wtctl_in(&project, &["rotate", "PORT", "--namespace", "api"])
        .code(0);
    let second = ports();
    assert_ne!(second[0], first[0]);
    assert_eq!(second[1], first[1]);
    let _used = listen(second[0]);

    sandbox
        .wtctl_in(&api_folder, &["rotate", "--namespace", "web", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environment":"[..]","rotated":[{"namespace":"web","variant":null,"name":"PORT"}],"removed":[],"renewed":[],"env_files":[],"warnings":[]}}

"#]]);
    let third = ports();
    assert_eq!(third[0], second[0]);
    assert_ne!(third[1], second[1]);

    for args in [&["rotate"][..], &["rotate", "PORT"]] {
        sandbox
            .wtctl_in(&api_folder, args)
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[namespace_not_found]: the project has no root namespace, the one whose folder is `.`; choose one with `--namespace <name>`; [DIR]/app/wtctl.yaml has: api, web

"#]]);
    }
    for args in [&["--namespace", "web"][..], &["PORT"]] {
        let args = [&["rotate", "--all", "--json"], args].concat();
        let failed = sandbox.wtctl_in(&project, &args).code(2);
        let failed: Value = serde_json::from_slice(&failed.get_output().stdout).unwrap();
        assert_eq!(failed["error"]["code"], "usage");
    }
    for args in [&["--namespace", "wbe"][..], &["PORT", "--namespace", "wbe"]] {
        sandbox
            .wtctl_in(&project, &[&["rotate"], args].concat())
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[namespace_not_found]: there is no namespace `wbe`; [DIR]/app/wtctl.yaml has: api, web

"#]]);
    }
    assert_eq!(ports(), third);
}

#[test]
fn a_value_that_is_left_behind_is_named_and_removed() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let web = |variables: &str| {
        format!(
            "project: w8n3r6ty\nnamespaces: {{web: {{path: web, variables: {{{variables}}}}}}}\n"
        )
    };
    let project = sandbox.project(&web(
        "PORT: {generate: port}, OLD_PORT: {generate: port}, TEXT: {generate: port}",
    ));
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let before = sandbox.data(&project, &["status"]);
    assert_eq!(before["leftovers"], json!([]));

    // A variable that now has a text has left its value behind too.
    write(&project, &web("PORT: {generate: port}, TEXT: a"));
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]
web.OLD_PORT has the port [..]
web.PORT has the port [..]
web.TEXT has the port [..]
the config no longer asks for web.OLD_PORT; run `wtctl rotate OLD_PORT --namespace web` to remove its value
the config no longer asks for web.TEXT; run `wtctl rotate TEXT --namespace web` to remove its value

"#]]);
    assert_eq!(
        sandbox.data(&project, &["status"])["leftovers"],
        json!([
            {"namespace": "web", "variant": null, "name": "OLD_PORT"},
            {"namespace": "web", "variant": null, "name": "TEXT"},
        ])
    );

    sandbox
        .wtctl_in(&project, &["rotate", "TEXT", "--namespace", "web"])
        .code(0)
        .stdout_eq(str![[r#"
removed from environment [..]: web.TEXT
running programs keep the old values until they are started again

"#]]);
    let left = sandbox.data(&project, &["status"]);
    assert_eq!(left["ports"][0], before["ports"][0]);
    assert_eq!(left["ports"][1], before["ports"][1]);
    assert_eq!(left["ports"].as_array().unwrap().len(), 2);

    sandbox
        .wtctl_in(&project, &["rotate", "--namespace", "web", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environment":"[..]","rotated":[{"namespace":"web","variant":null,"name":"PORT"}],"removed":[{"namespace":"web","variant":null,"name":"OLD_PORT"}],"renewed":[],"env_files":[],"warnings":[]}}

"#]]);
    // The namespace itself can be gone as well.
    write(&project, &config("A: 1"));
    sandbox
        .wtctl_in(&project, &["rotate"])
        .code(0)
        .stdout_eq(str![[r#"
namespace app has no generated value to rotate

"#]]);
    sandbox
        .wtctl_in(&project, &["rotate", "--namespace", "web"])
        .code(0);
    write(&project, &web("PORT: {generate: port}"));
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    write(&project, &config("A: 1"));
    sandbox
        .wtctl_in(&project, &["rotate", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
removed from environment [..]: web.PORT
running programs keep the old values until they are started again

"#]]);
    sandbox
        .wtctl_in(&project, &["rotate", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
environment [..] has no generated value to rotate

"#]]);
}

/// Records a resource that uses the variable `KEY` of the namespace `app`, as `attach` does.
fn record_user_of_key(sandbox: &Sandbox, environment: &str) {
    let request = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "request": "record_resource",
        "environment": environment,
        "record": {
            "name": {"namespace": "app", "name": "dev"},
            "kind": "newer",
            "details": {"record": null, "stands_for": {}},
            "uses": {"resources": [], "variables": [{"namespace": "app", "variant": null, "name": "KEY"}]},
            "settings": {"form": 1, "hash": "a"},
        },
        "wanted": [],
        "secrets": [],
    });
    let answer = sandbox.exchange(&format!("{request}\n"));
    assert!(answer.contains("\"creating\""), "{answer}");
}

#[test]
fn a_program_gets_the_old_value_while_a_resource_uses_it() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project(&config("KEY: {generate: text, secret: true}"));
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let environment = sandbox.data(&project, &["status"])["environment"].take();
    record_user_of_key(&sandbox, environment.as_str().unwrap());

    let first = sandbox.variable(&project, "KEY");
    let longer = config("KEY: {generate: text, secret: true, length: 64}");
    write(&project, &longer);
    assert_eq!(sandbox.variable(&project, "KEY"), first);

    sandbox.wtctl(&["server", "stop"]).code(0);
    server.exited();
    fs::remove_file(sandbox.key()).unwrap();
    let _server = sandbox.serve(&[]);
    sandbox
        .wtctl_in(&project, &["exec", "/bin/sh", "-c", "echo ${KEY-none}"])
        .code(0)
        .stdout_eq(str![[r#"
none

"#]])
        .stderr_eq(str![[r#"
warning: app.KEY is not set, because the value app.KEY cannot be decrypted; run `wtctl attach` to replace it

"#]]);
}

#[test]
fn a_name_without_a_generated_value_cannot_be_rotated() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&config("PORT: {generate: port}, LOG_LEVEL: debug"));
    sandbox
        .wtctl_in(&project, &["rotate", "LOG_LEVEL", "--namespace", "app"])
        .code(1)
        .stderr_eq(str![[r#"
error[not_attached]: [DIR]/app is not attached; run `wtctl attach` to give it an environment

"#]]);
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let before = sandbox.data(&project, &["status"]);

    sandbox
        .wtctl_in(&project, &["rotate", "LOG_LEVEL", "--namespace", "app"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[not_generated]: the value of app.LOG_LEVEL is fixed in the config; in this namespace, these can be rotated: PORT

"#]]);
    sandbox
        .wtctl_in(&project, &["rotate", "PROT", "--namespace", "app", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"not_generated","message":"there is no variable app.PROT in the config; in this namespace, these can be rotated: PORT"}}

"#]]);
    assert_eq!(sandbox.data(&project, &["status"]), before);
}

#[test]
fn status_works_with_a_config_that_cannot_be_used() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&config("PORT: {generate: port}"));
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    write(&project, &config("1ST: 1"));
    sandbox
        .wtctl_in(&project, &["status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/app","branch":"main","environment":"[..]","state":"attached","suspended":null,"current":true,"config":null,"pool":null,"ports":[{"namespace":"app","variant":null,"name":"PORT","port":[..]}],"leftovers":null,"resources":[],"hooks_due":null}}

"#]]);
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]
app.PORT has the port [..]

"#]]);
}
