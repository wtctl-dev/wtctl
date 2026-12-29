//! Hooks: which scripts of a project `wtctl attach` and `wtctl detach` run, when, and with what,
//! and what comes of one that fails.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;
#[expect(dead_code, reason = "each test file uses only a part of it")]
mod terminal;

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use snapbox::cmd::{Command, cargo_bin};
use snapbox::str;

use sandbox::{Sandbox, write_program};
use terminal::Terminal;

/// The programs that the steps need are not on the `PATH` of the sandbox.
const APPS: &str = "project: w8n3r6ty
base_branch: main
namespaces:
  api: {path: apps/api, variables: {PATH: '/usr/bin:/bin'}}
  root: {path: ., variables: {PATH: '/usr/bin:/bin'}}
  web: {path: web, variables: {PATH: '/usr/bin:/bin'}}
";

/// Writes its place into the log of the sandbox.
const LOG: &str = "echo \"${0##*/}\" >> \"$LOG\"";

/// The settings of the namespace `api` with these resources.
fn databases(resources: &str) -> String {
    format!(
        "project: w8n3r6ty\nbase_branch: main\nnamespaces:\n  api:\n    path: apps/api\n    \
         resources: {{{resources}}}\n    \
         variables: {{PATH: '/usr/bin:/bin', DATABASE_URL: '${{resource.dev.URL}}'}}\n  \
         web: {{path: web}}\n"
    )
}

/// Writes a step of a hook, such as `after-create/10-seed`, of the app in this folder.
fn write_step(app: &Path, step: &str, script: &str) {
    write_program(&app.join(".wtctl/hooks").join(step), script);
}

impl Sandbox {
    /// Creates a repository with this config, and commits it.
    fn project(&self, config: &str) -> PathBuf {
        let project = self.repository("shop", "main");
        for folder in ["apps/api", "web"] {
            fs::create_dir_all(project.join(folder)).unwrap();
        }
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        self.commit(&project);
        project
    }

    /// A `psql` that takes whatever it is asked for as done, and logs what it creates.
    fn psql(&self) {
        let script = "text=$(while read -r line; do echo \"$line\"; done)\n\
            case $text in\n\
            *is_superuser*) printf '%s\\n' localhost 5432 postgres 170000 on;;\n\
            *'DROP ROLE'*) echo 00000;;\n\
            *'CREATE DATABASE'*) echo database >> \"$LOG\";;\n\
            *'DROP DATABASE'*) echo dropped >> \"$LOG\";;\n\
            esac";
        write_program(&self.bin().join("psql"), script);
    }

    fn command_in(&self, directory: &Path, args: &[&str]) -> Command {
        self.command(cargo_bin!("wtctl"))
            .env("LOG", self.path.join("log"))
            .current_dir(directory)
            .args(args)
    }

    fn json(&self, directory: &Path, args: &[&str]) -> Value {
        let output = self.command_in(directory, args).arg("--json").output();
        serde_json::from_slice(&output.unwrap().stdout).unwrap()
    }

    /// `data` of a command that succeeds.
    fn data(&self, directory: &Path, args: &[&str]) -> Value {
        let mut document = self.json(directory, args);
        assert!(document["data"].is_object(), "{document}");
        document["data"].take()
    }

    /// The code and the message of a command that fails.
    fn error(&self, directory: &Path, args: &[&str]) -> (String, String) {
        let document = self.json(directory, args);
        let text = |name: &str| {
            let text = document["error"][name].as_str();
            text.unwrap_or_else(|| panic!("{document}")).to_owned()
        };
        (text("code"), text("message"))
    }

    /// What the steps have logged since the last time.
    fn log_lines(&self) -> Vec<String> {
        let log = fs::read_to_string(self.path.join("log")).unwrap_or_default();
        let _ = fs::remove_file(self.path.join("log"));
        log.lines().map(str::to_owned).collect()
    }

    fn hooks_due(&self, directory: &Path) -> Value {
        self.data(directory, &["status"])["hooks_due"].take()
    }
}

const NONE: [&str; 0] = [];

#[test]
fn validate_lists_the_steps_and_every_mistake() {
    let sandbox = Sandbox::new();
    let project = sandbox.project(APPS);
    write_step(&project, "after-create/10-migrate.sh", "");
    write_step(&project.join("apps/api"), "before-create/10-files", "");
    write_step(&project, "before-destroy/10-bucket.sh", "");
    write_step(&project.join("web"), "before-destroy/10-stop", "");

    let validate = |args: &[&str]| sandbox.wtctl_in(&project, &[&["validate"], args].concat());
    validate(&["--json"]).code(0).stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/shop/wtctl.yaml","namespaces":[{"name":"api","path":"apps/api"},{"name":"root","path":"."},{"name":"web","path":"web"}],"in_force":"main:wtctl.yaml","in_force_error":null,"hooks":[{"namespace":"api","hook":"before-create","step":"apps/api/.wtctl/hooks/before-create/10-files"},{"namespace":"root","hook":"after-create","step":".wtctl/hooks/after-create/10-migrate.sh"},{"namespace":"web","hook":"before-destroy","step":"web/.wtctl/hooks/before-destroy/10-stop"},{"namespace":"root","hook":"before-destroy","step":".wtctl/hooks/before-destroy/10-bucket.sh"}]}}

"#]]);
    validate(&[]).code(0).stdout_eq(str![[r#"
[DIR]/shop/wtctl.yaml is valid
namespace api has the folder apps/api
namespace root has the folder .
namespace web has the folder web
namespace api has the before-create step apps/api/.wtctl/hooks/before-create/10-files
namespace root has the after-create step .wtctl/hooks/after-create/10-migrate.sh
namespace web has the before-destroy step web/.wtctl/hooks/before-destroy/10-stop
namespace root has the before-destroy step .wtctl/hooks/before-destroy/10-bucket.sh
main:wtctl.yaml is in force, and says the same

"#]]);

    let hook = project.join(".wtctl/hooks/after-create");
    fs::write(hook.join("20-seed.sh"), "").unwrap();
    fs::write(hook.join("5-more.sh"), "").unwrap();
    validate(&["--json"]).code(1).stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"hook_invalid","message":"the hooks cannot run: [DIR]/shop/.wtctl/hooks/after-create/20-seed.sh: it is not executable; run `chmod +x` on it, and commit that; [DIR]/shop/.wtctl/hooks/after-create/5-more.sh: the name of a step starts with two digits and a hyphen, as in `05-migrate.sh`; rename it","problems":[{"file":"[DIR]/shop/.wtctl/hooks/after-create/20-seed.sh","line":null,"key":null,"message":"it is not executable; run `chmod +x` on it, and commit that"},{"file":"[DIR]/shop/.wtctl/hooks/after-create/5-more.sh","line":null,"key":null,"message":"the name of a step starts with two digits and a hyphen, as in `05-migrate.sh`; rename it"}]}}

"#]]);
    for name in ["20-seed.sh", "5-more.sh"] {
        fs::remove_file(hook.join(name)).unwrap();
    }

    fs::write(project.join(".gitignore"), "web/\n/.wtctl/\n").unwrap();
    let (code, message) = sandbox.error(&project, &["validate"]);
    assert_eq!(code, "hook_invalid");
    assert!(message.contains("10-migrate.sh: git ignores"), "{message}");
    assert!(!message.contains("10-files"), "{message}");
}

#[test]
fn a_mistake_keeps_attach_from_changing_anything() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "before-create/10-log", LOG);
    write_step(&project, "after-created/10-log", LOG);

    let (code, message) = sandbox.error(&project, &["attach"]);
    assert_eq!(code, "hook_invalid");
    assert!(message.contains("no hook `after-created`"), "{message}");
    let status = sandbox.data(&project, &["status"]);
    assert_eq!(status["state"], "not_attached");
    assert_eq!(status["hooks_due"], Value::Null);
    assert_eq!(sandbox.log_lines(), NONE);

    sandbox.data(&project, &["attach", "--no-hooks"]);
}

#[test]
fn the_steps_run_once_in_their_order() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    // The names say where they come from. The app `web` has none.
    for step in ["after-create/20-root", "after-create/10-root"] {
        write_step(&project, step, LOG);
    }
    let api = project.join("apps/api");
    write_step(&api, "before-create/30-api", LOG);
    write_step(&api, "after-create/05-api", LOG);

    sandbox
        .command_in(&project, &["attach", "--json"])
        .assert()
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/shop","environment":"[..]","created":true,"config":null,"warnings":[],"resources":[],"copies":[],"env_files":[],"hooks":[{"namespace":"api","hook":"before-create","step":"apps/api/.wtctl/hooks/before-create/30-api"},{"namespace":"root","hook":"after-create","step":".wtctl/hooks/after-create/10-root"},{"namespace":"root","hook":"after-create","step":".wtctl/hooks/after-create/20-root"},{"namespace":"api","hook":"after-create","step":"apps/api/.wtctl/hooks/after-create/05-api"}]}}

"#]])
        .stderr_eq(str![[r#"
running apps/api/.wtctl/hooks/before-create/30-api
running .wtctl/hooks/after-create/10-root
running .wtctl/hooks/after-create/20-root
running apps/api/.wtctl/hooks/after-create/05-api

"#]]);
    assert_eq!(
        sandbox.log_lines(),
        ["30-api", "10-root", "20-root", "05-api"]
    );

    // A step that comes later is for new environments.
    write_step(&project, "after-create/30-root", LOG);
    assert_eq!(sandbox.data(&project, &["attach"])["hooks"], json!([]));
    // The first one of an app is not.
    write_step(&project.join("web"), "after-create/10-web", LOG);
    assert_eq!(sandbox.hooks_due(&project), json!(["web"]));
    sandbox.data(&project, &["attach"]);
    assert_eq!(sandbox.log_lines(), ["10-web"]);
    assert_eq!(sandbox.hooks_due(&project), json!([]));
}

#[test]
fn hooks_come_from_the_branch_and_run_for_every_lease() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    sandbox.git(&project, &["switch", "--quiet", "-c", "with-hooks"]);
    write_step(&project, "after-create/10-log", LOG);
    sandbox.commit(&project);
    sandbox.git(&project, &["switch", "--quiet", "main"]);

    assert_eq!(
        sandbox.data(&project, &["lease", "without"])["hooks"],
        json!([])
    );
    for branch in ["a", "b"] {
        let args = ["lease", branch, "--from", "with-hooks"];
        let lease = sandbox.data(&project, &args);
        assert_eq!(sandbox.log_lines(), ["10-log"]);
        let worktree = Path::new(lease["worktree"].as_str().unwrap());
        sandbox.data(worktree, &["detach", "--yes"]);
    }
    let args = ["lease", "c", "--from", "with-hooks", "--no-hooks"];
    let lease = sandbox.data(&project, &args);
    assert_eq!(sandbox.log_lines(), NONE);
    let worktree = Path::new(lease["worktree"].as_str().unwrap());
    assert_eq!(sandbox.hooks_due(worktree), json!(["root"]));
}

#[test]
fn a_step_gets_what_exec_gives_a_program() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let api = project.join("apps/api");
    let path = ".wtctl/hooks/after-create/10-show";
    // The shell sets `_`, and wtctl itself has the others from the test.
    let show = "pwd; env | grep -v '^_=' | sort; echo to standard error >&2";
    write_step(&api, "after-create/10-show", show);
    let attach = sandbox.command_in(&api, &["attach", "--json"]);
    let attach = attach.stdin("not for a step").output().unwrap();
    let printed = String::from_utf8(attach.stderr).unwrap();
    assert!(printed.contains("to standard error"), "{printed}");
    serde_json::from_slice::<Value>(&attach.stdout).unwrap();

    let args = ["exec", "--namespace", "api", path];
    let exec = sandbox.command_in(&api, &args).output().unwrap();
    let by_hand = String::from_utf8(exec.stdout).unwrap();
    assert!(by_hand.contains("\nWTCTL_BRANCH=main\n"), "{by_hand}");
    let mut in_hook: Vec<_> = printed.lines().skip(1).collect();
    let only_here = ["WTCTL_HOOK=after-create", "WTCTL_NEW_RESOURCES="];
    for variable in only_here {
        let place = in_hook.iter().position(|line| *line == variable);
        in_hook.remove(place.unwrap_or_else(|| panic!("{variable}\n{printed}")));
    }
    in_hook.retain(|line| *line != "to standard error");
    assert_eq!(in_hook, by_hand.lines().collect::<Vec<_>>());
}

#[test]
fn a_step_that_reads_gets_the_end_of_the_input() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let read = "test \"$(cat)\" = '' && echo empty >> \"$LOG\"";
    write_step(&project, "after-create/10-read", read);
    let attach = sandbox.command_in(&project, &["attach"]);
    attach.stdin("an answer").assert().code(0);
    assert_eq!(sandbox.log_lines(), ["empty"]);
}

/// The variables of the steps show which databases there are.
#[test]
fn a_new_database_makes_the_hooks_of_its_namespace_due() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.psql();
    let project = sandbox.project(&databases("dev: {kind: postgres}"));
    let write = |resources: &str| {
        fs::write(project.join("wtctl.yaml"), databases(resources)).unwrap();
        sandbox.commit(&project);
    };
    let api = project.join("apps/api");
    let show =
        "echo \"$WTCTL_HOOK ${DATABASE_URL:+url} [${WTCTL_NEW_RESOURCES-unset}]\" >> \"$LOG\"";
    write_step(&api, "before-create/10-show", show);
    write_step(&api, "after-create/10-show", show);
    let web = project.join("web");
    write_step(&web, "after-create/10-web", LOG);

    // One that wtctl itself was given does not count.
    let attach = sandbox.command_in(&project, &["attach"]);
    let attach = attach.env("WTCTL_NEW_RESOURCES", "stray");
    attach.assert().code(0);
    assert_eq!(
        sandbox.log_lines(),
        [
            "before-create  [unset]",
            "database",
            "after-create url [dev]",
            "10-web",
        ]
    );

    write("dev: {kind: postgres}, test: {kind: postgres}");
    sandbox.data(&project, &["attach"]);
    assert_eq!(
        sandbox.log_lines(),
        [
            "before-create url [unset]",
            "database",
            "after-create url [test]"
        ]
    );

    // It is made from scratch, and the old one is still there at first.
    write("dev: {kind: postgres, server: {host: localhost}}, test: {kind: postgres}");
    sandbox.data(&project, &["attach"]);
    assert_eq!(
        sandbox.log_lines(),
        [
            "before-create url [unset]",
            "dropped",
            "database",
            "after-create url [dev]"
        ]
    );

    sandbox.data(&project, &["rotate", "--namespace", "api"]);
    sandbox.data(&project, &["attach"]);
    assert_eq!(sandbox.log_lines(), NONE);
}

#[test]
fn no_step_runs_when_a_check_fails() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    // The sandbox has no `psql`.
    let project = sandbox.project(&databases("dev: {kind: postgres}"));
    write_step(&project.join("web"), "before-create/10-log", LOG);
    let (code, _) = sandbox.error(&project, &["attach"]);
    assert_eq!(code, "resource_failed");
    assert_eq!(sandbox.log_lines(), NONE);
    assert!(!project.join(".wtctl").exists());
}

#[test]
fn a_failed_step_starts_its_namespace_again() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.psql();
    let project = sandbox.project(&databases("dev: {kind: postgres}"));
    let (api, web) = (project.join("apps/api"), project.join("web"));
    let show = "echo \"${0##*/} [$WTCTL_NEW_RESOURCES]\" >> \"$LOG\"";
    write_step(&api, "after-create/10-migrate", show);
    write_step(&api, "after-create/20-seed", &format!("{show}; exit 3"));
    write_step(&api, "after-create/30-more", show);
    write_step(&web, "after-create/10-web", LOG);

    let (code, message) = sandbox.error(&project, &["attach"]);
    assert_eq!(code, "hook_failed");
    for words in ["20-seed", "exit status: 3", "`wtctl attach`"] {
        assert!(message.contains(words), "{message}");
    }
    assert_eq!(
        sandbox.log_lines(),
        ["database", "10-migrate [dev]", "20-seed [dev]"]
    );
    let status = sandbox.data(&project, &["status"]);
    assert_eq!(status["state"], "attached");
    assert_eq!(status["resources"][0]["state"], "ready");
    assert_eq!(status["hooks_due"], json!(["api", "web"]));
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/shop (main) is attached to environment [..]
the resource api.dev of the kind `postgres` is ready
the create hooks of api are due; run `wtctl attach` to run them
the create hooks of web are due; run `wtctl attach` to run them

"#]]);

    // Those of `api` are done, although one of `web` fails.
    write_step(&api, "after-create/20-seed", show);
    write_step(&web, "after-create/10-web", &format!("{LOG}; kill -9 $$"));
    let (_, message) = sandbox.error(&project, &["attach"]);
    assert!(message.contains("signal: 9"), "{message}");
    assert_eq!(
        sandbox.log_lines(),
        [
            "10-migrate [dev]",
            "20-seed [dev]",
            "30-more [dev]",
            "10-web"
        ]
    );
    assert_eq!(sandbox.hooks_due(&project), json!(["web"]));

    write_step(&web, "after-create/10-web", LOG);
    let attached = sandbox.data(&project, &["attach"]);
    assert_eq!(attached["environment"], status["environment"]);
    assert_eq!(sandbox.log_lines(), ["10-web"]);
}

#[test]
fn a_failed_step_of_before_create_keeps_the_environment_and_creates_nothing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.psql();
    let project = sandbox.project(&databases("dev: {kind: postgres}"));
    let api = project.join("apps/api");
    write_step(&api, "before-create/10-log", LOG);
    write_step(&api, "before-create/20-fail", "exit 1");
    write_step(&api, "after-create/10-log", LOG);

    let (code, _) = sandbox.error(&project, &["attach"]);
    assert_eq!(code, "hook_failed");
    assert_eq!(sandbox.log_lines(), ["10-log"]);
    let status = sandbox.data(&project, &["status"]);
    assert_eq!(status["resources"], json!([]));
    assert_eq!(status["hooks_due"], json!(["api"]));
    let args = ["exec", "--namespace", "api", "true"];
    sandbox.wtctl_in(&project, &args).code(0);

    write_step(&api, "before-create/20-fail", "");
    let attached = sandbox.data(&project, &["attach"]);
    assert_eq!(attached["environment"], status["environment"]);
    assert_eq!(sandbox.log_lines(), ["10-log", "database", "10-log"]);
}

/// Nothing is recorded of the new database when the step fails.
#[test]
fn hooks_that_failed_before_a_rebuild_stay_due_without_it() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.psql();
    let old = databases("dev: {kind: postgres}");
    let project = sandbox.project(&old);
    let api = project.join("apps/api");
    write_step(&api, "before-create/10-log", LOG);
    sandbox.data(&project, &["attach"]);
    assert_eq!(sandbox.log_lines(), ["10-log", "database"]);

    let rebuilt = databases("dev: {kind: postgres, server: {host: localhost}}");
    fs::write(project.join("wtctl.yaml"), rebuilt).unwrap();
    sandbox.commit(&project);
    write_step(&api, "before-create/10-log", &format!("{LOG}; exit 1"));
    let (code, _) = sandbox.error(&project, &["attach"]);
    assert_eq!(code, "hook_failed");
    assert_eq!(sandbox.log_lines(), ["10-log"]);
    assert_eq!(sandbox.hooks_due(&project), json!(["api"]));

    fs::write(project.join("wtctl.yaml"), old).unwrap();
    sandbox.commit(&project);
    write_step(&api, "before-create/10-log", LOG);
    sandbox.data(&project, &["attach"]);
    assert_eq!(sandbox.log_lines(), ["10-log"]);
    assert_eq!(sandbox.hooks_due(&project), json!([]));
}

#[test]
fn a_step_without_an_interpreter() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "after-create/10-first", "");
    // Copied with its mode, the file is never open for writing here.
    let hook = project.join(".wtctl/hooks/after-create");
    let without = "tail -n +2 \"$1/10-first\" > \"$1/20-text\"; chmod +x \"$1/20-text\"";
    let write = Command::new("sh").args(["-c", without, "sh"]).arg(&hook);
    write.assert().success();
    let attach = sandbox.command_in(&project, &["attach"]).assert();
    // The shell that macOS then tries runs it.
    if cfg!(target_os = "linux") {
        attach.code(1).stderr_eq(str![[r#"
running .wtctl/hooks/after-create/10-first
running .wtctl/hooks/after-create/20-text
error[hook_failed]: the step .wtctl/hooks/after-create/20-text cannot be started: its first line has to name its interpreter, as in `#!/bin/sh`; the next `wtctl attach` starts again from the first step, so every step has to be safe to run twice

"#]]);
    }
}

#[test]
fn an_attach_that_was_killed_leaves_the_hooks_due() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "after-create/10-log", LOG);
    write_step(&project, "after-create/20-kill", "kill -9 $PPID");
    let attach = sandbox.command_in(&project, &["attach"]).output().unwrap();
    assert_eq!(attach.status.signal(), Some(9));
    assert_eq!(sandbox.hooks_due(&project), json!(["root"]));

    write_step(&project, "after-create/20-kill", LOG);
    sandbox.data(&project, &["attach"]);
    assert_eq!(sandbox.log_lines(), ["10-log", "10-log", "20-kill"]);
}

#[test]
fn without_hooks_they_stay_due() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "after-create/10-log", LOG);
    assert_eq!(sandbox.hooks_due(&project), json!([]));

    let attached = sandbox.data(&project, &["attach", "--no-hooks"]);
    assert_eq!(attached["hooks"], json!([]));
    assert_eq!(sandbox.hooks_due(&project), json!(["root"]));
    sandbox.data(&project, &["attach"]);
    assert_eq!(sandbox.log_lines(), ["10-log"]);
}

#[test]
fn a_step_cannot_start_the_hooks_again() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let wtctl = cargo_bin!("wtctl").display().to_string();
    let script = format!(
        "for command in attach 'attach --no-hooks' 'lease a' 'detach --yes' suspend; do\n\
         '{wtctl}' $command 2>&1 | head -n 1 >> \"$LOG\"\ndone\n\
         '{wtctl}' exec sh -c 'echo \"exec $WTCTL_HOOK\"' >> \"$LOG\""
    );
    write_step(&project, "after-create/10-again", &script);
    sandbox.data(&project, &["attach"]);
    let mut lines = sandbox.log_lines();
    assert_eq!(lines.pop().unwrap(), "exec after-create");
    assert_eq!(lines.len(), 5);
    for line in lines {
        assert!(line.starts_with("error[inside_hook]"), "{line}");
        assert!(line.contains("WTCTL_HOOK"), "{line}");
    }
    assert_eq!(sandbox.data(&project, &["status"])["state"], "attached");
}

#[test]
fn a_failed_lease_names_the_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "after-create/10-fail", "exit 1");
    sandbox.commit(&project);
    let (code, message) = sandbox.error(&project, &["lease", "login-page"]);
    assert_eq!(code, "hook_failed");
    let worktree = project.join(".wtctl/local/worktrees/shop-1");
    for words in [worktree.to_str().unwrap(), "is leased", "`wtctl attach`"] {
        assert!(message.contains(words), "{message}");
    }
    assert_eq!(sandbox.data(&worktree, &["status"])["pool"], "leased");
}

/// The requests can be sent again when the answer was lost.
#[test]
fn the_server_can_be_told_twice_and_says_when_the_environment_is_gone() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let attached = sandbox.data(&project, &["attach"]);
    let ask = |request: &str| -> Value {
        let request = json!({
            "version": env!("CARGO_PKG_VERSION"),
            "request": request,
            "environment": attached["environment"],
            "namespace": "api",
            "resources": [{"namespace": "api", "name": "gone"}],
        });
        serde_json::from_str(&sandbox.exchange(&format!("{request}\n"))).unwrap()
    };
    for _ in 0..2 {
        assert!(ask("finish_hooks")["ok"].is_object());
        assert_eq!(ask("read_hooks")["ok"]["finished_hooks"], json!(["api"]));
    }
    for _ in 0..2 {
        assert!(ask("begin_hooks")["ok"].is_object());
        assert_eq!(ask("read_hooks")["ok"]["finished_hooks"], Value::Null);
    }
    sandbox.data(&project, &["detach", "--yes"]);
    for request in ["begin_hooks", "finish_hooks", "read_hooks"] {
        assert_eq!(ask(request)["error"]["kind"], "no_environment");
    }
}

#[test]
fn the_destroy_hooks_run_around_the_removal() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.psql();
    let project = sandbox.project(&databases("dev: {kind: postgres}"));
    let (api, web) = (project.join("apps/api"), project.join("web"));
    let show = "echo \"${0##*/} ${PWD##*/} $WTCTL_HOOK ${DATABASE_URL:+url} \
                $WTCTL_ENVIRONMENT $WTCTL_WORKTREE\" >> \"$LOG\"";
    for (app, step) in [
        (&api, "before-destroy/10-api"),
        (&web, "before-destroy/10-web"),
        (&api, "after-destroy/20-api"),
    ] {
        write_step(app, step, show);
    }
    let attached = sandbox.data(&project, &["attach"]);
    // Only the create hooks can be due, and there is none.
    assert_eq!(attached["hooks"], json!([]));
    assert_eq!(sandbox.hooks_due(&project), json!([]));
    assert_eq!(sandbox.log_lines(), ["database"]);

    sandbox
        .command_in(&project, &["detach", "--yes", "--json"])
        .assert()
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/shop","environment":"[..]","warnings":[],"pool":null,"hooks":[{"namespace":"web","hook":"before-destroy","step":"web/.wtctl/hooks/before-destroy/10-web"},{"namespace":"api","hook":"before-destroy","step":"apps/api/.wtctl/hooks/before-destroy/10-api"},{"namespace":"api","hook":"after-destroy","step":"apps/api/.wtctl/hooks/after-destroy/20-api"}]}}

"#]])
        .stderr_eq(str![[r#"
running web/.wtctl/hooks/before-destroy/10-web
running apps/api/.wtctl/hooks/before-destroy/10-api
running apps/api/.wtctl/hooks/after-destroy/20-api

"#]]);
    let environment = attached["environment"].as_str().unwrap();
    let about = format!("{environment} {}", project.display());
    assert_eq!(
        sandbox.log_lines(),
        [
            format!("10-web web before-destroy  {about}"),
            format!("10-api api before-destroy url {about}"),
            "dropped".to_owned(),
            format!("20-api api after-destroy  {about}"),
        ]
    );

    let detached = sandbox.data(&project, &["detach"]);
    assert_eq!(detached["hooks"], json!([]));
    assert_eq!(sandbox.log_lines(), NONE);
}

#[test]
fn a_failed_step_of_before_destroy_keeps_everything() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.psql();
    let project = sandbox.project(&databases("dev: {kind: postgres}"));
    let api = project.join("apps/api");
    write_step(&api, "before-destroy/10-log", LOG);
    write_step(&api, "before-destroy/20-bucket", "exit 3");
    write_step(&api, "before-destroy/30-more", LOG);
    write_step(&api, "after-destroy/10-after", LOG);
    let attached = sandbox.data(&project, &["attach"]);
    sandbox.log_lines();

    for _ in 0..2 {
        let (code, message) = sandbox.error(&project, &["detach", "--yes"]);
        assert_eq!(code, "hook_failed");
        for words in [
            "20-bucket failed",
            "exit status: 3",
            "`wtctl detach --no-hooks`",
        ] {
            assert!(message.contains(words), "{message}");
        }
        assert_eq!(sandbox.log_lines(), ["10-log"]);
    }
    let status = sandbox.data(&project, &["status"]);
    assert_eq!(status["environment"], attached["environment"]);
    assert_eq!(status["resources"][0]["state"], "ready");

    let detached = sandbox.data(&project, &["detach", "--yes", "--no-hooks"]);
    assert_eq!(detached["hooks"], json!([]));
    assert_eq!(sandbox.log_lines(), ["dropped"]);
    let status = sandbox.data(&project, &["status"]);
    assert_eq!(status["state"], "not_attached");
}

#[test]
fn a_failed_step_of_after_destroy_is_a_warning() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let web = project.join("web");
    write_step(&web, "after-destroy/10-web", &format!("{LOG}; exit 1"));
    write_step(&web, "after-destroy/20-web", LOG);
    write_step(&project.join("apps/api"), "after-destroy/10-api", LOG);
    sandbox.data(&project, &["attach"]);

    let detached = sandbox.data(&project, &["detach", "--yes"]);
    assert_eq!(sandbox.log_lines(), ["10-web", "10-api"]);
    assert_eq!(detached["hooks"].as_array().unwrap().len(), 2);
    let [warning] = detached["warnings"].as_array().unwrap().as_slice() else {
        panic!("{detached}");
    };
    assert_eq!(warning["name"], "web/.wtctl/hooks/after-destroy/10-web");
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("exit status: 1"), "{message}");
    assert_eq!(sandbox.data(&project, &["status"])["state"], "not_attached");
}

#[test]
fn no_step_runs_before_the_answer() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    // A terminal has no `$LOG`.
    let log = format!("echo ran >> '{}'", sandbox.path.join("log").display());
    write_step(&project, "before-destroy/10-log", &log);
    sandbox.data(&project, &["attach"]);

    for (answer, expected) in [("n\r", NONE.as_slice()), ("y\r", &["ran"])] {
        let mut terminal = Terminal::run(&sandbox, &project, "detach");
        terminal.wait_for("Go on? [y/N] ");
        assert_eq!(sandbox.log_lines(), NONE);
        terminal.press(answer);
        terminal.ended();
        assert_eq!(sandbox.log_lines(), expected);
    }
}

#[test]
fn only_a_mistake_in_a_destroy_hook_keeps_detach_from_asking() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "before-destroy/10-log", LOG);
    sandbox.data(&project, &["attach"]);
    write_step(&project, "after-create/5-seed.sh", "");
    let step = project.join(".wtctl/hooks/after-destroy/10-text");
    fs::create_dir_all(step.parent().unwrap()).unwrap();
    fs::write(&step, "").unwrap();

    // Without `--yes`, it would say that there is no terminal.
    let (code, message) = sandbox.error(&project, &["detach"]);
    assert_eq!(code, "hook_invalid");
    for words in ["10-text", "`chmod +x`", "`wtctl detach --no-hooks`"] {
        assert!(message.contains(words), "{message}");
    }
    assert!(!message.contains("5-seed.sh"), "{message}");
    assert_eq!(sandbox.log_lines(), NONE);
    assert_eq!(sandbox.data(&project, &["status"])["state"], "attached");

    fs::remove_file(&step).unwrap();
    sandbox.data(&project, &["detach", "--yes"]);
    assert_eq!(sandbox.log_lines(), ["10-log"]);
}

/// A new project has the folders of the hooks, with a file in each that is no step.
#[test]
fn detach_needs_the_config_only_for_a_destroy_hook() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.repository("shop", "main");
    sandbox.data(&project, &["init"]);
    let config = fs::read_to_string(project.join("wtctl.yaml")).unwrap();
    sandbox.commit(&project);
    let set_config = |text: Option<&str>| {
        let path = project.join("wtctl.yaml");
        match text {
            Some(text) => fs::write(path, text).unwrap(),
            None => fs::remove_file(path).unwrap(),
        }
        sandbox.commit(&project);
    };
    let two_problems = "project: w8n3r6ty\nnamespaces: {a: {path: /a}, b: {path: /b}}\n";

    for (broken, code) in [
        (Some(two_problems), "config_invalid"),
        (None, "config_not_found"),
    ] {
        sandbox.data(&project, &["attach"]);
        set_config(broken);
        sandbox.data(&project, &["detach", "--yes"]);
        set_config(Some(&config));

        sandbox.data(&project, &["attach"]);
        set_config(broken);
        // It is not tracked, and no config says that the folder is that of an app.
        write_step(&project.join("app"), "before-destroy/10-log", LOG);
        let (found, message) = sandbox.error(&project, &["detach", "--yes"]);
        assert_eq!(found, code);
        assert!(message.contains("`wtctl detach --no-hooks`"), "{message}");
        assert_eq!(sandbox.data(&project, &["status"])["state"], "attached");
        if broken.is_some() {
            let detach = sandbox.command_in(&project, &["detach", "--yes"]);
            let printed = detach.output().unwrap().stderr;
            // Each problem has a line of its own, as in `wtctl env`.
            assert_eq!(String::from_utf8(printed).unwrap().lines().count(), 3);
            let document = sandbox.json(&project, &["detach", "--yes"]);
            let problems = document["error"]["problems"].as_array().unwrap();
            assert_eq!(problems.len(), 2);
        }

        sandbox.data(&project, &["detach", "--yes", "--no-hooks"]);
        fs::remove_dir_all(project.join("app")).unwrap();
        set_config(Some(&config));
    }
    assert_eq!(sandbox.log_lines(), NONE);
}

/// The line of a step that runs wtctl as another terminal would, which has no `WTCTL_HOOK`.
fn in_another_terminal(sandbox: &Sandbox, command: &str) -> String {
    let (path, wtctl) = (sandbox.bin(), cargo_bin!("wtctl"));
    let (path, wtctl) = (path.display(), wtctl.display());
    format!("PATH='{path}' WTCTL_HOOK= '{wtctl}' {command}")
}

/// Otherwise the step could delete what the next session has made there.
#[test]
fn no_other_command_gets_the_worktree_while_a_step_runs() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let tries = [
        "detach --yes",
        "detach --yes --no-hooks",
        "attach",
        "suspend",
    ];
    let tries = tries.map(|command| {
        let command = in_another_terminal(&sandbox, command);
        format!("{command} 2>&1 | /usr/bin/head -n 1 >> \"$LOG\"\n")
    });
    write_step(&project, "before-destroy/10-try", &tries.concat());
    write_step(&project, "after-destroy/10-try", &tries.concat());
    sandbox.commit(&project);
    let lease = sandbox.data(&project, &["lease", "a"]);
    let worktree = Path::new(lease["worktree"].as_str().unwrap());

    let detached = sandbox.data(worktree, &["detach", "--yes"]);
    assert_eq!(detached["pool"], "free");
    let lines = sandbox.log_lines();
    assert_eq!(lines.len(), 8);
    for line in lines {
        assert!(line.starts_with("error[detach_running]"), "{line}");
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "nothing tells the test that the step has ended"
)]
fn a_step_that_outlives_detach_keeps_the_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    // It gives up after a while, so that nothing is left of a test that fails.
    let wait = "exec > /dev/null 2>&1; kill -9 $PPID; tries=0\n\
                while [ ! -e ../go ] && [ $tries -lt 200 ]; do\n\
                /bin/sleep 0.05; tries=$((tries + 1))\ndone\n\
                echo ended >> \"$LOG\"";
    write_step(&project, "after-destroy/10-wait", wait);
    sandbox.data(&project, &["attach"]);
    let detach = sandbox.command_in(&project, &["detach", "--yes"]);
    assert_eq!(detach.output().unwrap().status.signal(), Some(9));

    for command in [["detach", "--yes"].as_slice(), &["attach"]] {
        let (code, _) = sandbox.error(&project, command);
        assert_eq!(code, "detach_running");
    }
    assert_eq!(sandbox.log_lines(), NONE);

    fs::write(sandbox.path.join("go"), "").unwrap();
    let mut tries = 0;
    while sandbox.json(&project, &["detach", "--yes"])["data"].is_null() {
        tries += 1;
        assert!(tries < 200, "the lock is still held");
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(sandbox.log_lines(), ["ended"]);
}

/// A step can delete all that git ignores, and the lock with it.
#[test]
fn an_environment_that_comes_while_a_step_runs_stays() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    let attach = in_another_terminal(&sandbox, "attach");
    let script = format!("/bin/rm -rf .wtctl/local; {attach}");

    write_step(&project, "before-destroy/10-other", &script);
    let old = sandbox.data(&project, &["attach"])["environment"].take();
    let (code, _) = sandbox.error(&project, &["detach", "--yes"]);
    assert_eq!(code, "not_confirmed");
    let new = sandbox.data(&project, &["status"])["environment"].take();
    assert!(new.is_string() && new != old, "{new}");

    let hooks = project.join(".wtctl/hooks");
    fs::rename(hooks.join("before-destroy"), hooks.join("after-destroy")).unwrap();
    let detached = sandbox.data(&project, &["detach", "--yes"]);
    assert_eq!(detached["environment"], new);
    assert_eq!(detached["warnings"][0]["name"], "worktree");
    let status = sandbox.data(&project, &["status"]);
    assert_eq!(status["state"], "attached");
    assert_ne!(status["environment"], new);
}

#[test]
fn a_variable_without_a_value_is_named_before_the_first_step() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nbase_branch: main\nnamespace: root\n\
                  variables: {BUCKET: '${vault.BUCKET}'}\n";
    let project = sandbox.project(config);
    write_step(&project, "before-destroy/10-bucket", "");
    write_step(&project, "after-destroy/10-files", "");
    sandbox.data(&project, &["attach"]);
    let detach = sandbox.command_in(&project, &["detach", "--yes"]).assert();
    detach.code(0).stderr_eq(str![[r#"
warning: root.BUCKET is not set, because the vault has no value BUCKET; store it with `wtctl vault set BUCKET`
running .wtctl/hooks/before-destroy/10-bucket
running .wtctl/hooks/after-destroy/10-files

"#]]);
}

#[test]
fn cleanup_runs_no_hooks() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(APPS);
    write_step(&project, "before-destroy/10-log", LOG);
    write_step(&project, "after-destroy/10-log", LOG);
    sandbox.commit(&project);
    sandbox.git(&project, &["worktree", "add", "--quiet", "../linked"]);
    let linked = sandbox.path.join("linked");
    let attached = sandbox.data(&linked, &["attach"]);
    fs::remove_dir_all(&linked).unwrap();

    let environment = attached["environment"].as_str().unwrap();
    let cleaned = sandbox.data(&project, &["cleanup", "--yes", environment]);
    assert_eq!(cleaned["removed"], json!([environment]));
    assert_eq!(sandbox.log_lines(), NONE);
}
