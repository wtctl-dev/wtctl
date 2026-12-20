//! Variables that refer to others.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use snapbox::str;

use sandbox::Sandbox;

impl Sandbox {
    /// Creates a repository that includes the configs of the apps `api` and `web`,
    /// with these variables. Nothing is committed, so the files are in force.
    fn project(&self, api: &str, web: &str) -> PathBuf {
        let project = self.repository("app", "main");
        let root = "project: w8n3r6ty\ninclude: [api, web]\n";
        fs::write(project.join("wtctl.yaml"), root).unwrap();
        for (name, variables) in [("api", api), ("web", web)] {
            fs::create_dir(project.join(name)).unwrap();
            write(&project, name, variables);
        }
        project
    }
}

fn write(project: &Path, name: &str, variables: &str) {
    let config = format!("namespace: {name}\nvariables:\n{variables}");
    fs::write(project.join(name).join("wtctl.yaml"), config).unwrap();
}

#[test]
fn an_app_gets_the_port_of_another() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(
        "  PORT: {generate: port}\n",
        "  API_URL: http://localhost:${api.PORT}\n  NAME: shop-${environment.id}\n",
    );
    let attached = sandbox.wtctl_in(&project, &["attach", "--json"]).code(0);
    let attached: serde_json::Value =
        serde_json::from_slice(&attached.get_output().stdout).unwrap();
    let environment = attached["data"]["environment"].as_str().unwrap();

    let print = |namespace, name| {
        let script = format!("echo ${name}");
        let args = ["exec", "--namespace", namespace, "/bin/sh", "-c", &script];
        let output = sandbox.wtctl_in(&project, &args).code(0);
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    };
    let port = print("api", "PORT");
    assert_eq!(print("web", "API_URL"), format!("http://localhost:{port}"));
    assert_eq!(print("web", "NAME"), format!("shop-{environment}\n"));
}

#[test]
fn nothing_is_run_with_a_circle_or_a_value_that_is_too_long() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("  HOST: a\n", "  API_URL: b\n");
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let exec = || {
        let script = "echo started >> runs";
        let args = ["exec", "--namespace", "web", "/bin/sh", "-c", script];
        sandbox.wtctl_in(&project, &args)
    };
    let runs = || fs::read_to_string(project.join("runs")).unwrap();
    exec().code(0);
    assert_eq!(runs(), "started\n");

    write(
        &project,
        "api",
        "  HOST: ${BASE_URL}\n  BASE_URL: ${web.API_URL}\n",
    );
    write(&project, "web", "  API_URL: ${api.HOST}\n");
    let circle = str![[r#"
error[config_invalid]: [DIR]/app/api/wtctl.yaml:4: variables.BASE_URL: it refers to itself: api.BASE_URL -> web.API_URL -> api.HOST -> api.BASE_URL

"#]];
    sandbox
        .wtctl_in(&project, &["validate"])
        .code(1)
        .stderr_eq(circle.clone());
    exec().code(1).stderr_eq(circle);

    let mut doubled = "  V40: a\n".to_owned();
    for i in 0..40 {
        writeln!(doubled, "  V{i}: ${{V{0}}}${{V{0}}}", i + 1).unwrap();
    }
    write(&project, "api", "  HOST: a\n");
    write(&project, "web", &doubled);
    exec().code(1).stderr_eq(str![[r#"
error[variable_too_long]: the variable web.V23 is too long: with the values of its references in place, its name and its value take up more than 131070 bytes, the most that a program can get

"#]]);
    assert_eq!(runs(), "started\n");
}
