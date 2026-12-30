//! The environment variables of a namespace.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::os::unix::fs::symlink;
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
fn no_folder_chooses_another_namespace() {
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
        ("", &["env", "--namespace", "web"], &web),
        ("apps/web", &["env", "--namespace", "app"], &app),
    ] {
        sandbox
            .wtctl_in(&project.join(folder), args)
            .code(0)
            .stdout_eq(expected.clone())
            .stderr_eq(str![""]);
    }
    for args in [["env"].as_slice(), &["exec", "echo", "started"]] {
        sandbox
            .wtctl_in(&project.join("apps/web/src"), args)
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[namespace_required]: this folder belongs to the namespace `web`, and not to the root namespace `app`; choose one with `--namespace web` or `--namespace app`

"#]]);
    }

    sandbox
        .wtctl_in(&project, &["env", "--namespace", "web", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environment":"[..]","namespace":"web","variant":null,"variables":[{"name":"LOG_LEVEL","value":"info"},{"name":"PORT","value":"3000"}],"warnings":[]}}

"#]]);
}

#[test]
fn a_folder_belongs_to_the_innermost_app_also_through_a_link() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(
        "project: w8n3r6ty
namespaces:
  root: {path: .}
  api: {path: apps/web/api}
  web: {path: apps/web}
",
    );
    // A branch can move an app while the config in force still has the old folder.
    fs::create_dir_all(project.join("packages/site/api/src")).unwrap();
    fs::create_dir(project.join("apps")).unwrap();
    symlink("../packages/site", project.join("apps/web")).unwrap();

    for (folder, app) in [
        ("apps/web", "web"),
        ("packages/site", "web"),
        ("apps/web/api/src", "api"),
        ("packages/site/api/src", "api"),
    ] {
        let failed = sandbox.wtctl_in(&project.join(folder), &["env"]).code(1);
        failed.stderr_eq(format!(
            "error[namespace_required]: [..] the namespace `{app}`, [..]\n"
        ));
    }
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
fn a_project_with_one_app_can_get_a_second_one() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let one_app = "project: w8n3r6ty\nnamespace: root\nvariables: {LOG_LEVEL: debug}\n";
    let project = sandbox.attached(one_app);
    let root = str![[r#"
LOG_LEVEL=debug

"#]];
    sandbox
        .wtctl_in(&project, &["env"])
        .code(0)
        .stdout_eq(root.clone());

    let web = project.join("apps/web");
    fs::create_dir_all(&web).unwrap();
    let config = "namespace: web\nvariables: {LOG_LEVEL: info}\n";
    fs::write(web.join("wtctl.yaml"), config).unwrap();
    let two_apps = format!("{one_app}include: [apps/web]\n");
    fs::write(project.join("wtctl.yaml"), two_apps).unwrap();
    sandbox.wtctl_in(&project, &["env"]).code(0).stdout_eq(root);
    sandbox
        .wtctl_in(&project, &["env", "--namespace", "web"])
        .code(0)
        .stdout_eq(str![[r#"
LOG_LEVEL=info

"#]]);
}

#[test]
fn there_is_no_such_namespace() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(
        "project: w8n3r6ty\nnamespaces:\n  web: {path: apps/web}\n  api: {path: apps/api}\n",
    );

    let web = project.join("apps/web");
    fs::create_dir_all(&web).unwrap();
    for folder in [&project, &web] {
        sandbox
            .wtctl_in(folder, &["env"])
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[namespace_not_found]: the project has no root namespace, the one whose folder is `.`; choose one with `--namespace <name>`; [DIR]/app/wtctl.yaml has: api, web

"#]]);
    }
    sandbox
        .wtctl_in(&project, &["env", "--namespace", "wbe"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[namespace_not_found]: there is no namespace `wbe`; [DIR]/app/wtctl.yaml has: api, web

"#]]);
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
