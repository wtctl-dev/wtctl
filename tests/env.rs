//! The environment variables of a namespace.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::path::PathBuf;

use snapbox::str;

use sandbox::Sandbox;

const TWO_APPS: &str = r#"project: w8n3r6ty
namespaces:
  app:
    path: .
    variables:
      LOG_LEVEL: debug
      GREETING: good day
      EMPTY: ""
      FLAGS: =ls
  web:
    path: apps/web
    variables:
      PORT: 3000
      LOG_LEVEL: info
    varaibles: {}
"#;

impl Sandbox {
    /// Creates a repository with this config, and attaches it.
    fn attached(&self, config: &str) -> PathBuf {
        let project = self.repository("app", "main");
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        self.wtctl_in(&project, &["attach"]).code(0);
        project
    }
}

#[test]
fn the_folder_chooses_the_namespace() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(TWO_APPS);
    for folder in ["apps/web/src", "apps/web-admin"] {
        fs::create_dir_all(project.join(folder)).unwrap();
    }

    let app = str![[r#"
EMPTY=
FLAGS='=ls'
GREETING='good day'
LOG_LEVEL=debug

"#]];
    let web = str![[r#"
LOG_LEVEL=info
PORT=3000

"#]];
    for (folder, args, expected) in [
        ("", ["env"].as_slice(), &app),
        ("apps/web-admin", &["env"], &app),
        ("apps/web", &["env"], &web),
        ("apps/web/src", &["env"], &web),
        ("", &["env", "--namespace", "web"], &web),
        ("apps/web", &["env", "--namespace", "app"], &app),
    ] {
        sandbox
            .wtctl_in(&project.join(folder), args)
            .code(0)
            .stdout_eq(expected.clone())
            .stderr_eq(str![""]);
    }

    sandbox
        .wtctl_in(&project.join("apps/web"), &["env", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environment":"[..]","namespace":"web","variables":[{"name":"LOG_LEVEL","value":"info"},{"name":"PORT","value":"3000"}],"warnings":[]}}

"#]]);
}

#[test]
fn a_shell_reads_the_values_back() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let values = ["it's me", "", "$HOME `id` \"\\", " two\nlines\n", "ä=~*;&"];
    let variables: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, value)| format!("      V{i}: {}", serde_json::json!(value)))
        .collect();
    let variables = variables.join("\n");
    let project = sandbox.attached(&format!(
        "project: w8n3r6ty\nnamespaces:\n  app:\n    path: .\n    variables:\n{variables}"
    ));

    let script = r#"eval "$("$1" env)"; printf '%s|' "$V0" "$V1" "$V2" "$V3" "$V4""#;
    let output = sandbox
        .command("/bin/sh")
        .current_dir(&project)
        .args(["-c", script, "sh"])
        .arg(snapbox::cmd::cargo_bin!("wtctl"))
        .assert()
        .code(0);
    let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert_eq!(printed, format!("{}|", values.join("|")));
}

#[test]
fn a_namespace_without_variables_prints_nothing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached("project: w8n3r6ty\nnamespaces: {app: {path: .}}\n");

    let output = sandbox.wtctl_in(&project, &["env"]).code(0);
    // A snapshot would not tell an empty line from nothing.
    assert_eq!(output.get_output().stdout, b"");
}

#[test]
fn there_is_no_such_namespace() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(
        "project: w8n3r6ty\nnamespaces:\n  web: {path: apps/web}\n  api: {path: apps/api}\n",
    );

    sandbox
        .wtctl_in(&project, &["env"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[namespace_not_found]: this folder is in no namespace; choose one with `--namespace <name>`; [DIR]/app/wtctl.yaml has: api, web

"#]]);
    sandbox
        .wtctl_in(&project, &["env", "--namespace", "wbe"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[namespace_not_found]: there is no namespace `wbe`; [DIR]/app/wtctl.yaml has: api, web

"#]]);
}

/// Somebody added an app, and forgot to add it to the root config.
#[test]
fn a_config_that_is_not_included_is_not_passed_over() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.repository("app", "main");
    for (folder, config) in [
        ("", "project: w8n3r6ty\ninclude: [web]\nnamespace: app\n"),
        ("web", "namespace: web\nvariables: {PORT: 3000}\n"),
        ("web/src", ""),
        ("api", "namespace: api\n"),
        ("api/src", ""),
    ] {
        fs::create_dir_all(project.join(folder)).unwrap();
        if !config.is_empty() {
            fs::write(project.join(folder).join("wtctl.yaml"), config).unwrap();
        }
    }
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    sandbox
        .wtctl_in(&project.join("web/src"), &["env"])
        .code(0)
        .stdout_eq(str![[r#"
PORT=3000

"#]]);
    for folder in ["api", "api/src"] {
        sandbox
            .wtctl_in(&project.join(folder), &["env"])
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[namespace_not_found]: [DIR]/app/api/wtctl.yaml is not part of the project; add its folder to `include` in [DIR]/app/wtctl.yaml, or choose a namespace with `--namespace <name>`

"#]]);
    }
    sandbox
        .wtctl_in(&project.join("api"), &["env", "--namespace", "web"])
        .code(0)
        .stdout_eq(str![[r#"
PORT=3000

"#]]);
}

/// In a project with one config, another one below it means nothing.
#[test]
fn a_second_config_in_the_folder_of_a_namespace_is_not_passed_over() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(TWO_APPS);
    fs::create_dir_all(project.join("apps/web/src")).unwrap();
    fs::write(project.join("apps/web/wtctl.yaml"), "namespace: web\n").unwrap();

    sandbox
        .wtctl_in(&project.join("apps/web/src"), &["env"])
        .code(1)
        .stderr_eq(str![[r#"
error[namespace_not_found]: [DIR]/app/apps/web/wtctl.yaml is not part of the project; delete it and put its settings into `namespaces` in [DIR]/app/wtctl.yaml, which does not use `include`, or choose a namespace with `--namespace <name>`

"#]]);
    sandbox.wtctl_in(&project, &["env"]).code(0);
}

#[test]
fn an_attached_worktree_is_needed() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    sandbox.wtctl_in(&project, &["init"]).code(0);

    sandbox
        .wtctl_in(&project, &["env"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[not_attached]: [DIR]/app is not attached; run `wtctl attach` to give it an environment

"#]]);
}

/// What is wrong with the environment is told first, as it has to be solved
/// first.
#[test]
fn a_config_that_cannot_be_used_does_not_hide_a_missing_environment() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.attached(TWO_APPS);
    let config = project.join("wtctl.yaml");
    let assert_error = |code: &str| {
        let output = sandbox.wtctl_in(&project, &["env"]).code(1);
        let error = String::from_utf8_lossy(&output.get_output().stderr).into_owned();
        assert!(error.starts_with(&format!("error[{code}]")), "{error}");
    };

    fs::write(&config, "project: 1\n").unwrap();
    assert_error("config_invalid");
    drop(server);
    assert_error("server_not_running");

    fs::remove_file(sandbox.database()).unwrap();
    let _server = sandbox.serve(&[]);
    assert_error("not_attached");
    fs::remove_file(&config).unwrap();
    assert_error("not_attached");
}
