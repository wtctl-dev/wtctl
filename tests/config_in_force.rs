//! Which config the commands follow.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use snapbox::str;

use sandbox::Sandbox;

/// A config that gives the variable `A` this value.
fn config(a: &str) -> String {
    format!(
        "project: w8n3r6ty\nbase_branch: main\nnamespaces: {{app: {{path: ., variables: {{A: {a}}}}}}}\n"
    )
}

/// The same with a database.
fn config_with_database(a: &str) -> String {
    let resources = "resources: {dev: {kind: postgres}}";
    config(a).replace("path: .,", &format!("path: ., {resources},"))
}

fn write(worktree: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let file = worktree.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

impl Sandbox {
    /// Creates a repository whose branch `main` holds these files.
    fn project(&self, files: &[(&str, &str)]) -> PathBuf {
        let project = self.repository("app", "main");
        write(&project, files);
        self.commit(&project);
        project
    }

    /// Adds a worktree on a new branch, and attaches it.
    fn attached_branch(&self, project: &Path, name: &str) -> PathBuf {
        let worktree = self.path.join(name);
        let args = ["worktree", "add", "--quiet", worktree.to_str().unwrap()];
        self.git(project, &args);
        self.wtctl_in(&worktree, &["attach"]).code(0);
        worktree
    }

    fn data(&self, folder: &Path, args: &[&str]) -> Value {
        let output = self
            .wtctl_in(folder, &[args, &["--json"]].concat())
            .code(0)
            .get_output()
            .stdout
            .clone();
        let mut answer: Value = serde_json::from_slice(&output).unwrap();
        answer["data"].take()
    }

    fn assert_env(&self, folder: &Path, variables: &str) {
        let output = self.wtctl_in(folder, &["env"]).code(0);
        let printed = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
        assert_eq!(printed.trim_end(), variables, "{}", folder.display());
    }
}

#[test]
fn every_worktree_follows_the_base_branch() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&[("README.md", "")]);
    sandbox.git(&project, &["branch", "old"]);
    let root = "project: w8n3r6ty\ninclude: [apps/web]\nnamespace: app\nvariables: {A: 1}\n";
    write(
        &project,
        &[
            ("wtctl.yaml", root),
            ("apps/web/wtctl.yml", "namespace: web\nvariables: {A: 2}\n"),
        ],
    );
    sandbox.commit(&project);
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    let changed = sandbox.attached_branch(&project, "changed");
    write(&changed, &[("wtctl.yaml", &config("3"))]);
    sandbox.commit(&changed);
    sandbox.assert_env(&changed, "A=1");
    let web = sandbox.data(&changed, &["env", "--namespace", "web"]);
    assert_eq!(web["variables"], json!([{"name": "A", "value": "2"}]));

    // A branch from before the config.
    sandbox.git(&changed, &["switch", "--quiet", "old"]);
    sandbox.assert_env(&changed, "A=1");
    sandbox.wtctl_in(&changed, &["detach", "--yes"]).code(0);
    sandbox.wtctl_in(&changed, &["attach"]).code(0);
    sandbox.wtctl_in(&changed, &["status", "--all"]).code(0);

    // Not even the worktree of the base branch follows what is not committed.
    write(&project, &[("wtctl.yaml", &root.replace("A: 1", "A: 4"))]);
    sandbox.assert_env(&project, "A=1");
    sandbox.commit(&project);
    sandbox.assert_env(&project, "A=4");
    sandbox.assert_env(&changed, "A=4");
}

#[test]
fn the_base_branch_is_looked_for_here_and_then_on_origin() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let origin = sandbox.project(&[("wtctl.yaml", &config("origin"))]);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "app", "clone"]);
    let clone = sandbox.path.join("clone");
    let other = config("other").replace("base_branch: main", "base_branch: other");
    write(&clone, &[("wtctl.yaml", &config("here"))]);
    sandbox.commit(&clone);
    sandbox.git(&clone, &["switch", "--quiet", "-c", "other"]);
    write(&clone, &[("wtctl.yaml", &other)]);
    sandbox.commit(&clone);
    sandbox.git(&clone, &["switch", "--quiet", "-c", "work"]);
    // Nothing is fetched, so nothing depends on the remote.
    fs::remove_dir_all(origin).unwrap();
    sandbox.wtctl_in(&clone, &["attach"]).code(0);

    sandbox.assert_env(&clone, "A=other");
    // This names no base branch. The default branch of `origin` is `main`.
    write(&clone, &[("wtctl.yaml", "project: 1\n")]);
    sandbox.assert_env(&clone, "A=here");
    sandbox.git(&clone, &["branch", "--quiet", "-D", "main"]);
    sandbox.assert_env(&clone, "A=origin");
}

/// Another branch could have another config, and nobody would notice.
#[test]
fn a_half_edited_config_does_not_lead_to_another_branch() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("main"))]);
    let develop = sandbox.attached_branch(&project, "develop");
    let text = config("develop").replace("base_branch: main", "base_branch: develop");
    write(&develop, &[("wtctl.yaml", &text)]);
    sandbox.commit(&develop);

    write(&develop, &[("wtctl.yaml", &text.replace('}', ""))]);
    sandbox.assert_env(&develop, "A=develop");
    write(
        &develop,
        &[("wtctl.yaml", "<<<<<<< HEAD\nbase_branch: develop\n")],
    );
    let output = sandbox.wtctl_in(&develop, &["env"]).code(1);
    let error = String::from_utf8_lossy(&output.get_output().stderr).into_owned();
    assert!(error.starts_with("error[config_invalid]"), "{error}");
    assert!(error.contains("develop/wtctl.yaml"), "{error}");
}

/// As in a clone that was made with `--filter`.
#[test]
fn a_file_that_git_does_not_hold_is_named() {
    let sandbox = Sandbox::new();
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    let lose = |object: &str| {
        let id = sandbox.git(&project, &["rev-parse", object]);
        let (folder, file) = id.trim_end().split_at(2);
        fs::remove_file(project.join(".git/objects").join(folder).join(file)).unwrap();
    };

    lose("main:wtctl.yaml");
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stderr_eq(str![[r#"
error[git_failed]: cannot read main:wtctl.yaml: `git` said: [..]; if this clone was made with `--filter`, run `git show main:wtctl.yaml` to fetch what is missing

"#]]);
    // It still checks the file that it was asked about.
    sandbox
        .wtctl_in(&project, &["validate"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app/wtctl.yaml is valid
namespace app has the folder .
the config on the base branch is in force, but cannot be used: cannot read main:wtctl.yaml: `git` said: [..]; if this clone was made with `--filter`, run `git show main:wtctl.yaml` to fetch what is missing

"#]]);
    lose("main^{tree}");
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stderr_eq(str![[r#"
error[git_failed]: cannot read main: `git` said: [..]; if this clone was made with `--filter`, run `git ls-tree -r main` to fetch what is missing

"#]]);
}

#[test]
fn settings_of_git_do_not_matter() {
    let sandbox = Sandbox::new();
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    for name in [
        "GIT_GLOB_PATHSPECS",
        "GIT_NOGLOB_PATHSPECS",
        "GIT_ICASE_PATHSPECS",
    ] {
        let validate = sandbox.command(snapbox::cmd::cargo_bin!("wtctl"));
        let validate = validate.current_dir(&project).env(name, "1");
        let output = validate.args(["validate", "--json"]).assert().code(0);
        let answer: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
        assert_eq!(answer["data"]["in_force_error"], Value::Null, "{name}");
    }
}

#[test]
fn there_is_no_config_anywhere() {
    let sandbox = Sandbox::new();
    let project = sandbox.project(&[]);

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stderr_eq(str![[r#"
error[config_not_found]: there is no config in [DIR]/app or on the base branch `main`; run `wtctl init` to create one, or switch to a branch that has it

"#]]);
}

#[test]
fn a_problem_on_the_base_branch_names_the_file_as_git_does() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    write(
        &project,
        &[
            (
                "wtctl.yaml",
                "project: w8n3r6ty\ninclude: [docs, link, both, web]\n",
            ),
            ("docs/a", ""),
            ("link/a", ""),
            ("both/wtctl.yaml", "namespace: both\n"),
            ("both/wtctl.yml", "namespace: both\n"),
            ("web/wtctl.yaml", "namespace: Web\n"),
        ],
    );
    symlink("../web/wtctl.yaml", project.join("link/wtctl.yaml")).unwrap();
    sandbox.commit(&project);
    fs::remove_file(project.join("wtctl.yaml")).unwrap();

    sandbox
        .wtctl_in(&project.join("docs"), &["attach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_invalid]: the configs main:wtctl.yaml and main:link/wtctl.yaml and main:both/wtctl.yaml and main:web/wtctl.yaml have 4 problems
main:wtctl.yaml:2: include: there is no config in `docs`
main:link/wtctl.yaml: it is a symbolic link; commit the file itself
main:both/wtctl.yaml: there can be only one config, but there is also main:both/wtctl.yml; delete all but one
main:web/wtctl.yaml:1: namespace: the name of a namespace holds only lower-case letters, digits and hyphens, starts with a letter, and is at most 32 characters long

"#]]);
    sandbox
        .wtctl_in(&project, &["attach", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"config_invalid","message":"the configs main:wtctl.yaml and main:link/wtctl.yaml and main:both/wtctl.yaml and main:web/wtctl.yaml have 4 problems","problems":[{"file":"main:wtctl.yaml","line":2,"key":"include","message":"there is no config in `docs`"},{"file":"main:link/wtctl.yaml","line":null,"key":null,"message":"it is a symbolic link; commit the file itself"},{"file":"main:both/wtctl.yaml","line":null,"key":null,"message":"there can be only one config, but there is also main:both/wtctl.yml; delete all but one"},{"file":"main:web/wtctl.yaml","line":1,"key":"namespace","message":"the name of a namespace holds only lower-case letters, digits and hyphens, starts with a letter, and is at most 32 characters long"}]}}

"#]]);
}

#[test]
fn one_worktree_can_use_another_config() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("1")), ("docs/a", "")]);
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let trial = sandbox.attached_branch(&project, "trial");
    let id = sandbox.data(&trial, &["status"])["environment"].clone();
    write(&trial, &[("wtctl.yaml", &config("2"))]);

    let file = trial.join("wtctl.yaml");
    let attached = sandbox.data(
        &trial.join("docs"),
        &["attach", "--config", "../wtctl.yaml"],
    );
    assert_eq!(
        attached,
        json!({"worktree": trial, "environment": id, "created": false, "config": file, "warnings": [], "resources": [], "copies": [], "env_files": [], "hooks": []})
    );
    sandbox.assert_env(&trial, "A=2");
    sandbox.assert_env(&project, "A=1");

    sandbox
        .wtctl_in(&trial, &["attach"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/trial is already attached to environment [..]
it uses the config [DIR]/trial/wtctl.yaml

"#]]);
    sandbox
        .wtctl_in(&trial, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/trial (trial) is attached to environment [..]
it uses the config [DIR]/trial/wtctl.yaml

"#]]);
    sandbox
        .wtctl_in(&trial, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE[..]  BRANCH  ENVIRONMENT  LAST USED               CONFIG
  [DIR]/app[..]  main    [..]     less than a minute ago
* [DIR]/trial[..]  trial   [..]     less than a minute ago  [DIR]/trial/wtctl.yaml

"#]]);
    let all = sandbox.data(&trial, &["status", "--all"]);
    assert_eq!(all["worktrees"][0]["config"], Value::Null);
    assert_eq!(all["worktrees"][1]["config"], json!(file));
    sandbox
        .wtctl_in(&trial, &["validate"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/trial/wtctl.yaml is valid
namespace app has the folder .
it is the config in force for this worktree

"#]]);

    let moved = sandbox.path.join("moved");
    let paths = [&trial, &moved].map(|path| path.to_str().unwrap());
    sandbox.git(&project, &[&["worktree", "move"], &paths[..]].concat());
    sandbox.assert_env(&moved, "A=2");

    sandbox
        .wtctl_in(&moved, &["attach", "--default-config"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/moved is already attached to environment [..]
it uses the config of the project again

"#]]);
    sandbox.assert_env(&moved, "A=1");
    assert_eq!(sandbox.data(&moved, &["status"])["environment"], id);
}

#[test]
fn a_config_that_cannot_be_used_is_not_recorded() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    write(
        &project,
        &[("good.yaml", &config("2")), ("bad.yaml", "project: 1\n")],
    );
    let attach = |args: &[&str], code| {
        let args = [&["attach"], args].concat();
        sandbox.wtctl_in(&project, &args).code(code)
    };

    attach(&["--config", "bad.yaml"], 1);
    assert!(!project.join(".wtctl").exists());
    attach(&["--config", "good.yaml"], 0);
    attach(&["--config", "bad.yaml"], 1);
    attach(&["--config", "gone.yaml"], 1).stderr_eq(str![[r#"
error[config_not_found]: there is no file gone.yaml

"#]]);
    attach(&["--config", "good.yaml", "--default-config"], 2);
    sandbox.assert_env(&project, "A=2");

    fs::remove_file(project.join("good.yaml")).unwrap();
    sandbox
        .wtctl_in(&project, &["env"])
        .code(1)
        .stderr_eq(str![[r#"
error[config_not_found]: there is no file [DIR]/app/good.yaml, the config that this worktree was attached with; run `wtctl attach --default-config` to go back to the config of the project

"#]]);
}

/// The values are those of the other config by then.
#[test]
fn a_worktree_goes_over_to_a_config_whose_resource_fails() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    write(&project, &[("trial.yaml", &config_with_database("2"))]);
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    // The sandbox has no `psql`.
    sandbox
        .wtctl_in(&project, &["attach", "--config", "trial.yaml"])
        .code(1)
        .stderr_eq(str![[r#"
error[resource_failed]: the resource app.dev cannot be created: there is no `psql` on the `PATH`; [..]

"#]]);
    sandbox.assert_env(&project, "A=2");
}

/// The database passes its check, and then nothing of it can be recorded.
#[test]
fn a_worktree_that_stays_unattached_keeps_the_config_it_had() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    let trial = ("trial.yaml", &*config("2"));
    write(&project, &[trial, ("bad.yaml", &config_with_database("3"))]);
    let used = sandbox.path.join("used");
    let psql = sandbox.bin().join("psql");
    // It works once. The lines are what it is asked for of the server and the user.
    let script = format!(
        "#!/bin/sh\nif [ -e '{used}' ]; then echo 'no more' >&2; exit 1; fi\n: > '{used}'\n\
         printf '%s\\n' localhost 5432 postgres 170000 on\n",
        used = used.display()
    );
    fs::write(&psql, script).unwrap();
    fs::set_permissions(&psql, Permissions::from_mode(0o755)).unwrap();
    let fail = || {
        sandbox
            .wtctl_in(&project, &["attach", "--config", "bad.yaml"])
            .code(1)
            .stderr_eq(str![[r#"
error[resource_failed]: the resource app.dev cannot be created: `psql` failed: no more

"#]]);
        fs::remove_file(&used).unwrap();
        let all = sandbox.data(&project, &["status", "--all"]);
        assert_eq!(all["unmatched"], json!([]));
    };

    fail();
    assert!(!project.join(".wtctl").exists());

    sandbox
        .wtctl_in(&project, &["attach", "--config", "trial.yaml"])
        .code(0);
    // The server has lost its records, so the worktree is not attached any more.
    drop(server);
    fs::remove_file(sandbox.database()).unwrap();
    let _server = sandbox.serve(&[]);
    fail();
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    sandbox.assert_env(&project, "A=2");
}

/// The choice belongs to the worktree it was made for, as long as that is
/// attached.
#[test]
fn how_long_another_config_is_used() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    write(&project, &[("trial.yaml", &config("2"))]);
    sandbox
        .wtctl_in(&project, &["attach", "--config", "trial.yaml"])
        .code(0);

    let copy = sandbox.path.join("copy");
    sandbox
        .command("/bin/cp")
        .arg("-a")
        .args([&project, &copy])
        .assert()
        .success();
    sandbox.wtctl_in(&copy, &["attach", "--override"]).code(0);
    sandbox.assert_env(&copy, "A=1");

    // The server has lost its records, and nobody asked for another config.
    drop(server);
    fs::remove_file(sandbox.database()).unwrap();
    let _server = sandbox.serve(&[]);
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    sandbox.assert_env(&project, "A=2");

    sandbox.wtctl_in(&project, &["detach", "--yes"]).code(0);
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    sandbox.assert_env(&project, "A=1");
}

#[test]
fn validate_checks_the_file_and_names_the_config_in_force() {
    let sandbox = Sandbox::new();
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    let validate = || sandbox.wtctl_in(&project, &["validate"]).code(0);

    write(
        &project,
        &[("wtctl.yaml", &format!("# new\n{}", config("1")))],
    );
    validate().stdout_eq(str![[r#"
[DIR]/app/wtctl.yaml is valid
namespace app has the folder .
main:wtctl.yaml is in force, and says the same

"#]]);
    write(&project, &[("wtctl.yaml", &config("2"))]);
    validate().stdout_eq(str![[r#"
[DIR]/app/wtctl.yaml is valid
namespace app has the folder .
main:wtctl.yaml is in force, and differs from this file
commit the changes on the base branch to put them in force, or try them in this worktree with `wtctl attach --config <file>`

"#]]);
    assert_eq!(
        sandbox.data(&project, &["validate"])["in_force"],
        "main:wtctl.yaml"
    );

    write(&project, &[("wtctl.yaml", "project: w8n3r6ty\n")]);
    sandbox.commit(&project);
    write(&project, &[("wtctl.yaml", &config("1"))]);
    sandbox
        .wtctl_in(&project, &["validate", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/app/wtctl.yaml","namespaces":[{"name":"app","path":"."}],"in_force":"main:wtctl.yaml","in_force_error":{"code":"config_invalid","message":"main:wtctl.yaml: it has no namespace, and needs one for each app; for a single app, add `namespace: root`","problems":[{"file":"main:wtctl.yaml","line":null,"key":null,"message":"it has no namespace, and needs one for each app; for a single app, add `namespace: root`"}]},"hooks":[]}}

"#]]);
    validate().stdout_eq(str![[r#"
[DIR]/app/wtctl.yaml is valid
namespace app has the folder .
main:wtctl.yaml is in force, but cannot be used: main:wtctl.yaml: it has no namespace, and needs one for each app; for a single app, add `namespace: root`
commit a correction on the base branch, or use this file in this worktree with `wtctl attach --config <file>`

"#]]);
}

/// Git holds only the path that a link leads to.
#[test]
fn validate_refuses_a_config_that_is_a_link() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    let root = "project: w8n3r6ty\ninclude: [web]\n";
    write(&project, &[("root", root), ("web/app", "namespace: web\n")]);
    symlink("root", project.join("wtctl.yaml")).unwrap();
    symlink("app", project.join("web/wtctl.yaml")).unwrap();

    sandbox
        .wtctl_in(&project, &["validate"])
        .code(1)
        .stderr_eq(str![[r#"
error[config_invalid]: the configs [DIR]/app/wtctl.yaml and [DIR]/app/web/wtctl.yaml have 2 problems
[DIR]/app/wtctl.yaml: it is a symbolic link, and could not be read from the base branch; put the file itself here
[DIR]/app/web/wtctl.yaml: it is a symbolic link, and could not be read from the base branch; put the file itself here

"#]]);
}

/// `status --all` lists the environments of one project.
#[test]
fn an_environment_of_another_project_is_not_unknown() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project(&[("wtctl.yaml", &config("1"))]);
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let other = config("1").replace("w8n3r6ty", "abcd2345");
    write(&project, &[("other.yaml", &other)]);
    sandbox
        .wtctl_in(&project, &["attach", "--config", "other.yaml"])
        .code(0);

    let mut all = sandbox.data(&project, &["status", "--all"]);
    // Only the status of all of them has it.
    let worktree = all["worktrees"][0].as_object_mut().unwrap();
    assert!(worktree.remove("last_used").unwrap().is_string());
    let mut current = sandbox.data(&project, &["status"]);
    // Only the status of one worktree has them.
    for field in [
        "ports",
        "leftovers",
        "resources",
        "hooks_due",
        "newer_version",
    ] {
        current.as_object_mut().unwrap().remove(field);
    }
    assert_eq!(all["worktrees"], json!([current]));
    assert_eq!(all["worktrees"][0]["state"], "attached");
}

#[test]
fn an_app_that_only_a_branch_has() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let root = "project: w8n3r6ty\nnamespace: app\ninclude: []\n";
    let project = sandbox.project(&[("wtctl.yaml", root)]);
    let branch = sandbox.attached_branch(&project, "branch");
    let files = [
        ("wtctl.yaml", &*root.replace("[]", "[api]")),
        ("api/wtctl.yaml", "namespace: api\nvariables: {A: 1}\n"),
    ];
    write(&branch, &files);
    sandbox.commit(&branch);
    let env = ["env", "--namespace", "api"];

    sandbox
        .wtctl_in(&branch, &env)
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[namespace_not_found]: there is no namespace `api`; main:wtctl.yaml has: app; if only the config of this worktree has it, use that one with `wtctl attach --config <file>` until it is on the base branch `main`

"#]]);
    sandbox
        .wtctl_in(&branch, &["attach", "--config", "wtctl.yaml"])
        .code(0);
    sandbox.wtctl_in(&branch, &env).code(0).stdout_eq(str![[r#"
A=1

"#]]);
}

#[test]
fn a_variant_that_only_a_branch_has() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let root = "project: w8n3r6ty\nnamespace: app\n";
    let project = sandbox.project(&[("wtctl.yaml", root)]);
    let branch = sandbox.attached_branch(&project, "branch");
    let with_variant = format!("{root}variants: {{test: {{}}}}\n");
    write(&branch, &[("wtctl.yaml", &with_variant)]);

    sandbox
        .wtctl_in(&branch, &["env", "--variant", "test"])
        .code(1)
        .stderr_eq(str![[r#"
error[variant_not_found]: the namespace `app` has no variant `test`; in main:wtctl.yaml, its variants are: none; if only the config of this worktree has it, use that one with `wtctl attach --config <file>` until it is on the base branch `main`

"#]]);
}

#[test]
fn a_root_namespace_that_only_a_branch_has() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let web = "project: w8n3r6ty\nnamespaces:\n  web: {path: web}\n";
    let project = sandbox.project(&[("wtctl.yaml", web)]);
    let branch = sandbox.attached_branch(&project, "branch");
    let with_root = format!("{web}  root: {{path: ., variables: {{A: 1}}}}\n");
    write(&branch, &[("wtctl.yaml", &with_root)]);
    sandbox.commit(&branch);

    for command in ["env", "rotate"] {
        sandbox
            .wtctl_in(&branch, &[command])
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[namespace_not_found]: the project has no root namespace, the one whose folder is `.`; choose one with `--namespace <name>`; main:wtctl.yaml has: web; if only the config of this worktree has it, use that one with `wtctl attach --config <file>` until it is on the base branch `main`

"#]]);
    }
    sandbox
        .wtctl_in(&branch, &["attach", "--config", "wtctl.yaml"])
        .code(0);
    sandbox.assert_env(&branch, "A=1");
}
