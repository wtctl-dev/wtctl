//! Checking the project config.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;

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
namespace app has the folder .

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl_in(&project, &["validate", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/app/wtctl.yaml","namespaces":[{"name":"app","path":"."}]}}

"#]]);
    let changes = sandbox.git(&project, &["status", "--porcelain"]);
    assert_eq!(changes, "?? wtctl.yaml\n");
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
