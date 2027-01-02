//! Telling of a newer wtctl. The tests write what a server of a release would have found out,
//! because that of a test never asks.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use snapbox::cmd::{Command, cargo_bin};
use snapbox::str;

use sandbox::{Sandbox, Server};

impl Sandbox {
    /// A server, and an attached worktree.
    fn project(&self) -> (Server, PathBuf) {
        let server = self.serve(&[]);
        let project = self.repository("app", "main");
        let config = "project: w8n3r6ty\nnamespace: root\n";
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        self.wtctl_in(&project, &["attach"]).code(0);
        (server, project)
    }

    fn newest(&self) -> PathBuf {
        self.path.join("state/wtctl/newest-release.json")
    }

    fn found(&self, text: &str) {
        fs::write(self.newest(), text).unwrap();
    }

    fn settings(&self, text: &str) {
        let folder = self.path.join("config/wtctl");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("settings.yaml"), text).unwrap();
    }
}

const NEWER: &str = r#"{"version":"99.0.0","asked_at":1797588240}"#;

#[test]
fn both_status_commands_end_with_the_notice() {
    let sandbox = Sandbox::new();
    let (_server, project) = sandbox.project();
    sandbox.found(NEWER);
    let installed = sandbox.path.join("home/.local/bin/wtctl");
    fs::create_dir_all(installed.parent().unwrap()).unwrap();
    // If this process wrote the file, a test that starts a program at that moment could keep it
    // open, and it could not be run.
    let copied = Command::new("cp").arg(cargo_bin!("wtctl")).arg(&installed);
    copied.assert().success();
    let run = |args: &[&str]| {
        let wtctl = sandbox.command(&installed).current_dir(&project);
        wtctl.args(args).assert().code(0).stderr_eq(str![""])
    };

    run(&["status"]).stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]

wtctl 99.0.0 is available, and this is [VERSION].
Whether to upgrade is for the user to decide:
  curl -fsSL https://wtctl.dev/install.sh | sh

"#]]);
    run(&["server", "status"]).stdout_eq(str![[r#"
...
auto-start is off

wtctl 99.0.0 is available, and this is [VERSION].
Whether to upgrade is for the user to decide:
  curl -fsSL https://wtctl.dev/install.sh | sh

"#]]);
    // The output can belong to another program.
    run(&["exec", "git", "branch", "--show-current"]).stdout_eq(str![[r#"
main

"#]]);

    // This one is not where the script would put the new one.
    let elsewhere = sandbox.wtctl_in(&project, &["status"]).code(0);
    let printed = String::from_utf8_lossy(&elsewhere.get_output().stdout).into_owned();
    let last = printed.lines().last().unwrap();
    assert!(
        last.contains("install.sh | WTCTL_INSTALL_DIR="),
        "{printed}"
    );
}

#[test]
fn there_is_no_notice_without_a_reason_for_one() {
    let sandbox = Sandbox::new();
    let (server, project) = sandbox.project();
    let newer = |args: &[&str]| {
        let printed = sandbox.wtctl_in(&project, args).code(0);
        let printed: Value = serde_json::from_slice(&printed.get_output().stdout).unwrap();
        printed["data"]["newer_version"].clone()
    };
    let both = || {
        let status = newer(&["status", "--json"]);
        assert_eq!(status, newer(&["server", "status", "--json"]));
        status
    };

    sandbox.found(NEWER);
    assert_eq!(both(), "99.0.0");
    // After a mistake, nobody knows whether the user has turned it off.
    for settings in ["version_check: false", "version_chek: false"] {
        sandbox.settings(settings);
        assert!(both().is_null(), "{settings}");
    }
    sandbox.settings("version_check: true");
    for version in [env!("CARGO_PKG_VERSION"), "0.0.1", "99.0.0 run this"] {
        sandbox.found(&NEWER.replace("99.0.0", version));
        assert!(both().is_null(), "{version}");
    }

    // A server that was built from source cannot be upgraded with the script.
    sandbox.found(NEWER);
    sandbox.wtctl(&["server", "stop"]).code(0);
    server.exited();
    let _server = sandbox.serve(&[]);
    for _ in 0..100 {
        if !sandbox.newest().exists() {
            return;
        }
        pause();
    }
    panic!("the server has not removed {}", sandbox.newest().display());
}

#[expect(
    clippy::disallowed_methods,
    reason = "no async runtime runs in these tests"
)]
fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(50));
}
