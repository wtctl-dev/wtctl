//! The env files that `wtctl attach` and `wtctl rotate` write, and what the commands say about
//! them.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use snapbox::cmd::cargo_bin;
use snapbox::str;

use sandbox::Sandbox;

/// The address in `web` has the port of `api`, and no branch has the folder of `old`.
const CONFIG: &str = "\
project: w8n3r6ty
namespaces:
  root:
    path: .
    env_files: [.env]
    copy: [.env]
    variables: {PORT: {generate: port}}
  api:
    path: apps/api
    variables: {PORT: {generate: port}}
  web:
    path: apps/web
    env_files: [.env.local, .env]
    variables:
      API_URL: http://localhost:${api.PORT}
      GREETING: it's me
      JSON: '{\"a\": \"$b\"}'
      LINES: \"one \\n #two\"
  old:
    path: apps/old
    env_files: [.env]
    variables: {A: 1}
";

impl Sandbox {
    /// Creates a repository with this config, whose `.gitignore` lists `.env*`.
    fn project(&self, config: &str) -> PathBuf {
        let project = self.repository("app", "main");
        fs::create_dir_all(project.join("apps/web")).unwrap();
        fs::write(project.join("apps/web/index.html"), "").unwrap();
        fs::write(project.join(".gitignore"), ".env*\n").unwrap();
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        self.commit(&project);
        project
    }

    fn linked_worktree(&self, project: &Path) -> PathBuf {
        let linked = self.path.join("linked");
        let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
        self.git(project, &args);
        linked
    }

    fn data(&self, folder: &Path, args: &[&str]) -> Value {
        let output = self.wtctl_in(folder, &[args, &["--json"]].concat()).code(0);
        let mut answer: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
        answer["data"].take()
    }

    /// What a program prints that `wtctl exec` runs.
    fn in_exec(&self, worktree: &Path, namespace: &str, script: &str) -> Vec<u8> {
        let args = ["exec", "--namespace", namespace, "/bin/sh", "-c", script];
        let output = self.wtctl_in(worktree, &args).code(0);
        output.get_output().stdout.clone()
    }

    /// What a shell prints that has read the file.
    fn after_reading(&self, file: &Path, script: &str) -> Vec<u8> {
        let output = self
            .command("/bin/sh")
            .args(["-c", &format!(". \"$0\"; {script}")])
            .arg(file)
            .assert()
            .code(0);
        output.get_output().stdout.clone()
    }
}

fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap()
}

/// The names and messages of the warnings in `data`.
fn warnings(data: &Value) -> Vec<(&str, &str)> {
    let warnings = data["warnings"].as_array().unwrap().iter();
    warnings
        .map(|w| (w["name"].as_str().unwrap(), w["message"].as_str().unwrap()))
        .collect()
}

#[test]
fn every_worktree_has_files_with_the_values_that_exec_gives() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project(CONFIG);
    fs::write(main.join(".env"), "MINE=1\n").unwrap();
    let linked = sandbox.linked_worktree(&main);

    // In the main checkout, the file is that of the developer. The other worktree gets a copy
    // of the one that is there by then.
    for worktree in [&main, &linked] {
        sandbox.wtctl_in(worktree, &["attach"]).code(0);
        let root = r#"printf '%s|' "$PORT" "$MINE""#;
        let web = r#"printf '%s|' "$API_URL" "$GREETING" "$JSON" "$LINES""#;
        for (namespace, file, script) in [
            ("root", ".env", root),
            ("web", "apps/web/.env", web),
            ("web", "apps/web/.env.local", web),
        ] {
            let expected = sandbox.in_exec(worktree, namespace, script);
            let found = sandbox.after_reading(&worktree.join(file), script);
            assert_eq!(found, expected, "{file}");
        }
        assert!(!worktree.join("apps/old").exists());
    }
    assert_ne!(read(&main, ".env"), read(&linked, ".env"));

    fs::remove_file(linked.join("apps/web/.env")).unwrap();
    let files = &sandbox.data(&linked, &["attach"])["env_files"];
    let expected = json!([
        {"path": ".env", "namespace": "root", "variant": null, "action": "kept"},
        {"path": "apps/web/.env", "namespace": "web", "variant": null, "action": "written"},
        {"path": "apps/web/.env.local", "namespace": "web", "variant": null, "action": "kept"},
    ]);
    assert_eq!(*files, expected);

    sandbox.wtctl_in(&linked, &["detach", "--yes"]).code(0);
    assert!(linked.join(".env").exists());
}

#[test]
fn a_variable_that_cannot_be_written_is_left_out_with_one_warning() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(
        "project: w8n3r6ty
namespace: root
env_files: [.env]
variables:
  GREETING: it's \"me\"
  LOG_LEVEL: debug
  REGION: ${shell.MY_REGION}
  STRIPE_KEY: ${vault.STRIPE_KEY}
",
    );

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(0)
        .stdout_eq(str![[r#"
attached [DIR]/app to new environment [..]
wrote the variables of root to .env

"#]])
        .stderr_eq(str![[r#"
warning: the vault has no value STRIPE_KEY; store it with `wtctl vault set STRIPE_KEY`
warning: root.GREETING is not in .env, because the tools that read such files do not agree on how to write its value; `wtctl exec` gives it to a program
warning: root.REGION is not set, because the shell has no variable MY_REGION

"#]]);
    snapbox::assert_data_eq!(
        read(&project, ".env"),
        str![[r#"
# Written by wtctl, which replaces the whole file. Change wtctl.yaml or the vault instead.
LOG_LEVEL=debug

"#]]
    );

    // `rotate` does not check the vault first, so it names that value too.
    let rotated = sandbox.data(&project, &["rotate"]);
    let names: Vec<_> = warnings(&rotated)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["root.GREETING", "root.REGION", "root.STRIPE_KEY"]);

    let stored = sandbox
        .command(cargo_bin!("wtctl"))
        .current_dir(&project)
        .args(["vault", "set", "STRIPE_KEY"])
        .stdin("sk_test_1")
        .assert();
    stored.code(0).stdout_eq(str![[r#"
stored for project w8n3r6ty: STRIPE_KEY
`wtctl attach` writes what is stored into the env files of a worktree

"#]]);
    assert!(!read(&project, ".env").contains("STRIPE_KEY"));
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    assert!(read(&project, ".env").contains("STRIPE_KEY=sk_test_1\n"));
}

#[test]
fn a_file_that_a_commit_could_take_is_named() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\nenv_files: [.env, .env.test, ':vars']\n";
    let project = sandbox.project(config);
    fs::write(project.join(".env.test"), "A=1\n").unwrap();
    sandbox.git(&project, &["add", "--force", ".env.test"]);

    // Git sets this for its hooks when it is run with `--literal-pathspecs`.
    let attach = sandbox.command(cargo_bin!("wtctl")).arg("attach");
    let attach = attach.env("GIT_LITERAL_PATHSPECS", "1");
    attach.current_dir(&project).assert().code(0);

    let data = sandbox.data(&project, &["attach"]);
    let warnings = warnings(&data);
    let names: Vec<_> = warnings.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, [".env.test", ":vars"]);
    assert!(warnings[0].1.contains("`.gitignore`"), "{warnings:?}");
    assert!(read(&project, ".env.test").starts_with("# Written by wtctl"));
}

#[test]
fn a_submodule_that_was_not_fetched_stays_empty() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(CONFIG);
    let commit = sandbox.git(&project, &["rev-parse", "HEAD"]);
    let submodule = format!("160000,{},apps/old", commit.trim_end());
    let add = ["update-index", "--add", "--cacheinfo", &submodule];
    sandbox.git(&project, &add);
    sandbox.git(&project, &["commit", "--quiet", "--message", "Submodule"]);
    let linked = sandbox.linked_worktree(&project);

    sandbox.wtctl_in(&linked, &["attach"]).code(0);
    sandbox.wtctl_in(&linked, &["rotate"]).code(0);
    let mut content = fs::read_dir(linked.join("apps/old")).unwrap();
    assert!(content.next().is_none());
}

#[test]
fn a_file_that_cannot_be_written_does_not_undo_the_rest() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(CONFIG);
    let blocked = project.join("apps/web/.env");
    fs::create_dir(&blocked).unwrap();
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stderr_eq(str![[r#"
error[environment_file_failed]: cannot write [DIR]/app/apps/web/.env: Is a directory (os error 21)

"#]]);

    let environment = sandbox.data(&project, &["status"])["environment"].clone();
    fs::remove_dir(&blocked).unwrap();
    let attached = sandbox.data(&project, &["attach"]);
    assert_eq!(attached["environment"], environment);
    let before = read(&project, "apps/web/.env");

    // The file of one app gets the new port of another.
    let rotate = ["rotate", "--namespace", "api"];
    let rotated = sandbox.data(&project, &rotate);
    let actions = rotated["env_files"].as_array().unwrap().iter();
    let actions: Vec<_> = actions.map(|file| &file["action"]).collect();
    assert_eq!(actions, ["kept", "written", "written"]);
    let after = read(&project, "apps/web/.env");
    assert_ne!(after, before);
    let port = sandbox.in_exec(&project, "api", "printf %s \"$PORT\"");
    let url = format!(
        "API_URL=http://localhost:{}\n",
        String::from_utf8(port).unwrap()
    );
    assert!(after.contains(&url), "{after}");

    fs::remove_file(&blocked).unwrap();
    fs::create_dir(&blocked).unwrap();
    sandbox
        .wtctl_in(&project, &rotate)
        .code(1)
        .stderr_eq(str![[r#"
error[environment_file_failed]: the values were replaced, but the env files do not have them yet: cannot write [DIR]/app/apps/web/.env: Is a directory (os error 21); run `wtctl attach` to write them

"#]]);
}
