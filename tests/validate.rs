//! Checking the project config.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::os::unix::fs::symlink;

use snapbox::str;

use sandbox::Sandbox;

#[test]
fn the_config_that_init_creates_is_valid() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    sandbox.wtctl_in(&project, &["init"]).code(0);

    sandbox
        .wtctl_in(&project, &["validate"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app/wtctl.yaml is valid
namespace root has the folder .
it is the config in force for this worktree

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl_in(&project, &["validate", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/app/wtctl.yaml","namespaces":[{"name":"root","path":"."}],"in_force":"[DIR]/app/wtctl.yaml","in_force_error":null,"hooks":[]}}

"#]]);
    let changes = sandbox.git(&project, &["status", "--porcelain"]);
    assert_eq!(changes, "?? .wtctl/\n?? AGENTS.md\n?? wtctl.yaml\n");
}

/// Rules that are broken, settings that wtctl does not know and folders that
/// are not there.
#[test]
fn every_kind_of_problem_is_reported() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    let config = "\
project: w8n3r6ty
namespaces:
  Web:
    path: .
    varaibles: {}
  api:
    path: apps/api
    variables:
      1ST: a
";
    fs::write(project.join("wtctl.yaml"), config).unwrap();

    sandbox
        .wtctl_in(&project, &["validate"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_invalid]: the config [DIR]/app/wtctl.yaml has 4 problems
[DIR]/app/wtctl.yaml:3: namespaces.Web: the name of a namespace holds only lower-case letters, digits and hyphens, starts with a letter, and is at most 32 characters long
[DIR]/app/wtctl.yaml:5: namespaces.Web.varaibles: there is no such setting
[DIR]/app/wtctl.yaml:7: namespaces.api.path: there is no folder `apps/api`
[DIR]/app/wtctl.yaml:9: namespaces.api.variables.1ST: the name of a variable holds only letters, digits and underscores, and does not start with a digit

"#]]);
    sandbox
        .wtctl_in(&project, &["validate", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"config_invalid","message":"the config [DIR]/app/wtctl.yaml has 4 problems","problems":[{"file":"[DIR]/app/wtctl.yaml","line":3,"key":"namespaces.Web","message":"the name of a namespace holds only lower-case letters, digits and hyphens, starts with a letter, and is at most 32 characters long"},{"file":"[DIR]/app/wtctl.yaml","line":5,"key":"namespaces.Web.varaibles","message":"there is no such setting"},{"file":"[DIR]/app/wtctl.yaml","line":7,"key":"namespaces.api.path","message":"there is no folder `apps/api`"},{"file":"[DIR]/app/wtctl.yaml","line":9,"key":"namespaces.api.variables.1ST","message":"the name of a variable holds only letters, digits and underscores, and does not start with a digit"}]}}

"#]]);
}

#[test]
fn an_unknown_setting_or_a_missing_folder_alone_is_a_problem() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    let validate = |config: &str| {
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        sandbox.wtctl_in(&project, &["validate"]).code(1)
    };

    validate("project: w8n3r6ty\nnamespaces: {app: {path: .}}\nname: app\n").stderr_eq(str![[r#"
error[config_invalid]: [DIR]/app/wtctl.yaml:3: name: there is no such setting

"#]]);
    validate("project: w8n3r6ty\nnamespaces:\n  web: {path: apps/web}\n").stderr_eq(str![[r#"
error[config_invalid]: [DIR]/app/wtctl.yaml:3: namespaces.web.path: there is no folder `apps/web`

"#]]);
}

/// No server is running, so `attach` fails before it asks for one.
#[test]
fn a_resource_of_an_unknown_kind_stops_every_command() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    let config = "\
project: w8n3r6ty
namespace: app
resources:
  dev:
    kind: postgress
";
    fs::write(project.join("wtctl.yaml"), config).unwrap();
    sandbox.commit(&project);

    for command in ["validate", "attach"] {
        // `attach` uses the config of the base branch.
        sandbox
            .wtctl_in(&project, &[command])
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[config_invalid]: [..]wtctl.yaml:5: resources.dev.kind: there is no kind `postgress`; the kinds are: `compose`, `postgres`

"#]]);
    }
}

#[test]
fn a_reference_can_name_a_port_of_a_compose_file() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    let validate = |variable: &str| {
        let config = format!(
            "project: w8n3r6ty
namespace: api
resources:
  stack: {{kind: compose, file: compose.yaml, ports: {{db: {{service: pg, port: 5432}}}}}}
variables: {{DB: '{variable}'}}
"
        );
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        sandbox.wtctl_in(&project, &["validate"])
    };
    validate("${resource.stack.PROJECT}:${api.resource.stack.ports.db}").code(0);
    validate("${resource.stack.ports.bd}").code(1).stderr_eq(str![[r#"
error[config_invalid]: [..]wtctl.yaml:5: variables.DB: it refers to `api.resource.stack.ports.bd`, but `stack` has no such output; its outputs are: `PROJECT`, `ports.db`; for the text `${`, write `$${`

"#]]);
}

#[test]
fn included_configs_are_checked_from_any_folder() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    for (folder, config) in [
        ("", "project: w8n3r6ty\ninclude: [web, api, admin]\n"),
        ("web", "namespace: web\nproject: w8n3r6ty\n"),
        ("api", "namespace: api\nname: api\n"),
        ("admin", "namespace: admin\n"),
    ] {
        fs::create_dir_all(project.join(folder)).unwrap();
        fs::write(project.join(folder).join("wtctl.yaml"), config).unwrap();
    }

    sandbox
        .wtctl_in(&project.join("admin"), &["validate"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_invalid]: the configs [DIR]/app/web/wtctl.yaml and [DIR]/app/api/wtctl.yaml have 2 problems
[DIR]/app/web/wtctl.yaml:2: project: it belongs in the root config only
[DIR]/app/api/wtctl.yaml:2: name: there is no such setting

"#]]);
    sandbox
        .wtctl_in(&project.join("admin"), &["validate", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"config_invalid","message":"the configs [DIR]/app/web/wtctl.yaml and [DIR]/app/api/wtctl.yaml have 2 problems","problems":[{"file":"[DIR]/app/web/wtctl.yaml","line":2,"key":"project","message":"it belongs in the root config only"},{"file":"[DIR]/app/api/wtctl.yaml","line":2,"key":"name","message":"there is no such setting"}]}}

"#]]);
}

/// Folders are compared by their names, so each can have only one.
#[test]
fn a_folder_behind_a_symbolic_link_is_a_problem() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    fs::create_dir_all(project.join("real/web")).unwrap();
    fs::write(project.join("real/web/wtctl.yaml"), "namespace: web\n").unwrap();
    for (to, link) in [("real", "link"), (".", "top"), ("/", "out")] {
        symlink(to, project.join(link)).unwrap();
    }
    let validate = |config: &str| {
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        sandbox.wtctl_in(&project, &["validate"]).code(1)
    };

    validate(
        "\
project: w8n3r6ty
namespaces:
  web: {path: link/web}
  top: {path: top}
  out: {path: out}
",
    )
    .stderr_eq(str![[r#"
error[config_invalid]: the config [DIR]/app/wtctl.yaml has 3 problems
[DIR]/app/wtctl.yaml:3: namespaces.web.path: `link/web` leads through a symbolic link; write `real/web`
[DIR]/app/wtctl.yaml:4: namespaces.top.path: `top` is a symbolic link to the root; write `.`
[DIR]/app/wtctl.yaml:5: namespaces.out.path: `out` leads out of the worktree, through a symbolic link

"#]]);
    validate("project: w8n3r6ty\ninclude: [link/web]\n").stderr_eq(str![[r#"
error[config_invalid]: [DIR]/app/wtctl.yaml:2: include: `link/web` leads through a symbolic link; write `real/web`

"#]]);
}

/// A submodule is a repository of its own too.
#[test]
fn an_app_in_another_repository_cannot_be_included() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    let inner = sandbox.repository("app/vendor", "main");
    fs::create_dir(inner.join("web")).unwrap();
    fs::write(inner.join("web/wtctl.yaml"), "namespace: web\n").unwrap();
    let validate = |config: &str| {
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        sandbox.wtctl_in(&project, &["validate"])
    };

    validate("project: w8n3r6ty\ninclude: [vendor/web]\n")
        .code(1)
        .stderr_eq(str![[r#"
error[config_invalid]: [DIR]/app/wtctl.yaml:2: include: `vendor` is a repository of its own, in which this project is not found; a project with an app in it has to use `namespaces` in place of `include`

"#]]);
    validate("project: w8n3r6ty\nnamespaces: {web: {path: vendor/web}}\n").code(0);
}

#[test]
fn there_can_be_only_one_config() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    for name in ["wtctl.yaml", "wtctl.yml"] {
        fs::write(project.join(name), "").unwrap();
    }

    sandbox
        .wtctl_in(&project, &["validate", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"config_invalid","message":"[DIR]/app/wtctl.yaml: there can be only one config, but there is also [DIR]/app/wtctl.yml; delete all but one","problems":[{"file":"[DIR]/app/wtctl.yaml","line":null,"key":null,"message":"there can be only one config, but there is also [DIR]/app/wtctl.yml; delete all but one"}]}}

"#]]);
}
