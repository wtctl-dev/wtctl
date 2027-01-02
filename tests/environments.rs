//! The environment of a worktree: attaching, recognising it after the folder was
//! moved or copied, reporting on it, detaching, cleaning up after a worktree
//! that was deleted, and listing the environments of every project.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;
mod terminal;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{Value, json};
use snapbox::str;

use sandbox::{Sandbox, write_program};
use terminal::{STDERR, STDOUT, Terminal};

impl Sandbox {
    /// Creates a repository with a committed config, and without a folder `.wtctl`.
    fn project(&self, name: &str) -> PathBuf {
        let repository = self.repository(name, "main");
        self.wtctl_in(&repository, &["init"]).code(0);
        fs::remove_dir_all(repository.join(".wtctl")).unwrap();
        self.commit(&repository);
        repository
    }

    /// Creates a repository with a committed config of the project `id`.
    fn project_with_id(&self, name: &str, id: &str) -> PathBuf {
        let repository = self.repository(name, "main");
        fs::write(
            repository.join("wtctl.yaml"),
            format!("project: {id}\nnamespaces: {{root: {{path: .}}}}\n"),
        )
        .unwrap();
        self.commit(&repository);
        repository
    }

    fn linked_worktree(&self, repository: &Path, name: &str) -> PathBuf {
        let path = self.path.join(name);
        let args = ["worktree", "add", "--quiet", path.to_str().unwrap()];
        self.git(repository, &args);
        path
    }

    fn copy(&self, folder: &Path) -> PathBuf {
        let copy = folder.with_extension("copy");
        self.command("/bin/cp")
            .arg("-a")
            .args([folder, &copy])
            .assert()
            .success();
        copy
    }

    /// The document that wtctl prints.
    fn json(&self, directory: &Path, args: &[&str]) -> Value {
        let output = self.command(snapbox::cmd::cargo_bin!("wtctl"));
        let output = output.current_dir(directory).args(args).arg("--json");
        serde_json::from_slice(&output.output().unwrap().stdout).unwrap()
    }

    /// The error code of a command that fails.
    fn error(&self, directory: &Path, args: &[&str]) -> String {
        let document = self.json(directory, args);
        let code = document["error"]["code"].as_str();
        code.unwrap_or_else(|| panic!("{document}")).to_owned()
    }

    /// Attaches a worktree that has no environment yet, and returns the ID.
    fn attach(&self, worktree: &Path, args: &[&str]) -> String {
        let data = &self.json(worktree, &[&["attach"], args].concat())["data"];
        assert_eq!(data["created"], true, "{data}");
        data["environment"].as_str().unwrap().to_owned()
    }

    /// The state of a worktree and the ID of its environment.
    fn state(&self, worktree: &Path) -> (String, Option<String>) {
        let data = &self.json(worktree, &["status"])["data"];
        let text = |name: &str| data[name].as_str().map(str::to_owned);
        (text("state").unwrap(), text("environment"))
    }

    fn unmatched(&self, worktree: &Path) -> Value {
        self.json(worktree, &["status", "--all"])["data"]["unmatched"].take()
    }

    /// The IDs of the environments that no worktree has.
    fn unmatched_ids(&self, worktree: &Path) -> Vec<String> {
        let unmatched = self.unmatched(worktree);
        let unmatched = unmatched.as_array().unwrap().iter();
        unmatched
            .map(|e| e["environment"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Changes the database behind the server's back, as time would.
    fn database_execute(&self, sql: &str, id: &str) {
        let database = Connection::open(self.database()).unwrap();
        database.execute(sql, [id]).unwrap();
    }
}

fn attached_to(id: &str) -> (String, Option<String>) {
    ("attached".to_owned(), Some(id.to_owned()))
}

/// The path of every file in `folder`.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path);
        }
    }
    found.sort();
    found
}

#[test]
fn a_worktree_is_attached_once() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let linked = sandbox.linked_worktree(&project, "linked");

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(0)
        .stdout_eq(str![[r#"
attached [DIR]/app to new environment [..]

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app is already attached to environment [..]

"#]]);
    assert_eq!(sandbox.git(&project, &["status", "--porcelain"]), "");

    sandbox
        .wtctl_in(&linked, &["attach", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/linked","environment":"[..]","created":true,"config":null,"warnings":[],"resources":[],"copies":[],"env_files":[],"hooks":[]}}

"#]]);
    let (_, environment) = sandbox.state(&linked);
    assert_ne!(sandbox.state(&project).1, environment);
    for args in [["attach"].as_slice(), &["attach", "--override"]] {
        let data = &sandbox.json(&linked, args)["data"];
        assert_eq!(data["created"], false);
        assert_eq!(data["environment"].as_str(), environment.as_deref());
    }
}

#[test]
fn a_worktree_of_a_bare_repository_is_attached() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.project("app");
    sandbox.git(
        &sandbox.path,
        &["clone", "--quiet", "--bare", "app", "bare"],
    );
    let linked = sandbox.linked_worktree(&sandbox.path.join("bare"), "linked");

    let id = sandbox.attach(&linked, &[]);

    let mut all = sandbox.json(&linked, &["status", "--all"]);
    let last_used = all["data"]["worktrees"][0]["last_used"].take();
    assert!(last_used.is_string(), "{last_used}");
    // The bare repository is not a worktree.
    assert_eq!(
        all["data"],
        json!({
            "worktrees": [{
                "worktree": linked,
                "branch": "linked",
                "environment": id,
                "state": "attached",
                "suspended": null,
                "current": true,
                "config": null,
                "pool": null,
                "last_used": null,
            }],
            "unmatched": [],
        })
    );
}

#[test]
fn a_worktree_keeps_its_environment_when_it_changes() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);

    sandbox.git(&project, &["switch", "--quiet", "-c", "other"]);
    assert_eq!(sandbox.state(&project), attached_to(&id));

    let moved = sandbox.path.join("folder/moved");
    fs::create_dir(sandbox.path.join("folder")).unwrap();
    fs::rename(&project, &moved).unwrap();
    assert_eq!(sandbox.state(&moved), attached_to(&id));
}

#[test]
fn a_copy_does_not_touch_the_environment_of_the_original() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let linked = sandbox.linked_worktree(&project, "linked");

    // Git takes the copy of a linked worktree for the original.
    for original in [project, linked] {
        let id = sandbox.attach(&original, &[]);
        let copy = sandbox.copy(&original);

        for command in ["attach", "detach", "env"] {
            assert_eq!(sandbox.error(&copy, &[command]), "worktree_copied");
        }
        assert_eq!(sandbox.state(&copy), ("copied".to_owned(), None));
        assert_eq!(sandbox.state(&original), attached_to(&id));

        let own = sandbox.attach(&copy, &["--override"]);
        assert_ne!(own, id);
        assert_eq!(sandbox.state(&copy), attached_to(&own));
        assert_eq!(sandbox.state(&original), attached_to(&id));
    }
}

#[test]
fn a_copy_is_told_how_to_attach() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    sandbox.attach(&project, &[]);
    let copy = sandbox.copy(&project);

    sandbox
        .wtctl_in(&copy, &["attach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[worktree_copied]: [DIR]/app.copy counts as a copy: its `.wtctl/local` folder was copied from another worktree, or was recreated, as by `git stash --all`; run `wtctl attach --override` to give it an environment of its own

"#]]);
    sandbox
        .wtctl_in(&copy, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app.copy (main) counts as a copy: its `.wtctl/local` folder was copied or recreated
run `wtctl attach --override` to give it an environment of its own

"#]]);
}

#[test]
fn a_lost_database_gives_new_environments() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let lost = sandbox.attach(&project, &[]);

    sandbox.wtctl(&["server", "stop"]).code(0);
    server.exited();
    fs::remove_file(sandbox.database()).unwrap();
    let _server = sandbox.serve(&[]);

    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is not attached: the server does not know its environment
run `wtctl attach` to give it a new one

"#]]);
    assert_eq!(sandbox.state(&project), ("unknown".to_owned(), None));
    assert_eq!(sandbox.error(&project, &["env"]), "not_attached");
    let new = sandbox.attach(&project, &[]);
    assert_ne!(new, lost);
    assert_eq!(sandbox.state(&project), attached_to(&new));
}

#[test]
fn a_server_is_needed_only_where_an_environment_is_named() {
    let sandbox = Sandbox::new();
    let project = sandbox.project("app");

    assert_eq!(sandbox.error(&project, &["attach"]), "server_not_running");
    assert!(!project.join(".wtctl").exists());
    assert_eq!(sandbox.state(&project), ("not_attached".to_owned(), None));
    sandbox.wtctl_in(&project, &["detach"]).code(0);

    let server = sandbox.serve(&[]);
    let id = sandbox.attach(&project, &[]);
    drop(server);
    let before = files(&project);
    for args in [
        ["attach"].as_slice(),
        &["detach"],
        &["env"],
        &["rotate"],
        &["status"],
        &["status", "--all"],
    ] {
        assert_eq!(sandbox.error(&project, args), "server_not_running");
    }
    assert_eq!(files(&project), before);

    let _server = sandbox.serve(&[]);
    assert_eq!(sandbox.state(&project), attached_to(&id));
}

#[test]
fn a_worktree_that_cannot_be_written_to() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    fs::set_permissions(&project, Permissions::from_mode(0o555)).unwrap();

    let failed = sandbox.wtctl_in(&project, &["attach"]);

    // Otherwise the folder could not be removed.
    fs::set_permissions(&project, Permissions::from_mode(0o755)).unwrap();
    failed.code(1).stdout_eq(str![""]).stderr_eq(str![[r#"
error[environment_file_failed]: cannot create [DIR]/app/.wtctl: Permission denied (os error 13)

"#]]);
    assert_eq!(sandbox.unmatched(&project), json!([]));
}

/// A repository can come from anybody, and can hold links to the files of the
/// person who clones it.
#[test]
fn a_link_in_the_repository_is_not_followed() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let mine = sandbox.path.join("mine");
    fs::write(&mine, "mine").unwrap();
    fs::create_dir_all(project.join(".wtctl/local")).unwrap();
    symlink(&mine, project.join(".wtctl/local/.gitignore")).unwrap();
    sandbox.commit(&project);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "app", "clone"]);
    let clone = sandbox.path.join("clone");

    sandbox.attach(&clone, &[]);
    assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");

    let outside = sandbox.path.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::remove_dir_all(project.join(".wtctl/local")).unwrap();
    symlink(&outside, project.join(".wtctl/local")).unwrap();
    sandbox.commit(&project);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "app", "second"]);
    let second = sandbox.path.join("second");
    assert_eq!(
        sandbox.error(&second, &["attach"]),
        "environment_file_failed"
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn what_the_project_has_in_the_folder_stays() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let status = || sandbox.git(&project, &["status", "--porcelain", "-uall"]);
    let hook = project.join(".wtctl/hooks/README.md");

    sandbox.attach(&project, &[]);
    fs::create_dir(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "mine").unwrap();
    assert_eq!(status(), "?? .wtctl/hooks/README.md\n");
    sandbox.commit(&project);

    sandbox.wtctl_in(&project, &["detach", "--yes"]).code(0);
    assert!(!project.join(".wtctl/local").exists());
    assert_eq!(status(), "");

    // The check of the database fails, so `attach` takes back what it did.
    let psql = sandbox.bin().join("psql");
    fs::write(&psql, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&psql, Permissions::from_mode(0o755)).unwrap();
    let config = "project: w8n3r6ty\nnamespace: root\nresources: {dev: {kind: postgres}}\n";
    fs::write(project.join("wtctl.yaml"), config).unwrap();
    sandbox.commit(&project);
    assert_eq!(sandbox.error(&project, &["attach"]), "resource_failed");
    assert!(!project.join(".wtctl/local").exists());
    assert_eq!(status(), "");
}

#[test]
fn a_database_that_another_program_has_locked() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let database = Connection::open(sandbox.database()).unwrap();
    database.execute_batch("BEGIN EXCLUSIVE").unwrap();

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[database_failed]: the server could not use its database; the reason is in its log, [LOG], or in the terminal where `wtctl server` runs

"#]]);
    assert!(!project.join(".wtctl").exists());
}

#[test]
fn attaching_needs_a_config_that_can_be_used() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.repository("app", "main");

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stderr_eq(str![[r#"
error[config_not_found]: there is no config in [DIR]/app; run `wtctl init` to create one, or switch to a branch that has it

"#]]);
    fs::write(
        project.join("wtctl.yaml"),
        "project: w8n3r6ty\nname: \"app\n",
    )
    .unwrap();
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stderr_eq(str![[r#"
error[config_invalid]: [DIR]/app/wtctl.yaml:2: this is not valid YAML: unclosed quote

"#]]);

    let broken = "project: w8n3r6ty\nnamespaces:\n  app: {}\n  Web: {path: /srv}\n";
    fs::write(project.join("wtctl.yaml"), broken).unwrap();
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_invalid]: the config [DIR]/app/wtctl.yaml has 3 problems
[DIR]/app/wtctl.yaml:3: namespaces.app: it has no `path`, the folder of the app; `.` is the root of the worktree
[DIR]/app/wtctl.yaml:4: namespaces.Web: the name of a namespace holds only lower-case letters, digits and hyphens, starts with a letter, and is at most 32 characters long
[DIR]/app/wtctl.yaml:4: namespaces.Web.path: `/srv` is absolute; write it relative to the root of the worktree

"#]]);
    sandbox
        .wtctl_in(&project, &["attach", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"config_invalid","message":"the config [DIR]/app/wtctl.yaml has 3 problems","problems":[{"file":"[DIR]/app/wtctl.yaml","line":3,"key":"namespaces.app","message":"it has no `path`, the folder of the app; `.` is the root of the worktree"},{"file":"[DIR]/app/wtctl.yaml","line":4,"key":"namespaces.Web","message":"the name of a namespace holds only lower-case letters, digits and hyphens, starts with a letter, and is at most 32 characters long"},{"file":"[DIR]/app/wtctl.yaml","line":4,"key":"namespaces.Web.path","message":"`/srv` is absolute; write it relative to the root of the worktree"}]}}

"#]]);
    assert!(!project.join(".wtctl").exists());
}

#[test]
fn nothing_is_kept_outside_the_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let linked = sandbox.linked_worktree(&project, "linked");
    let repository = project.join(".git");
    let before = files(&repository);

    sandbox.attach(&linked, &[]);

    assert_eq!(files(&repository), before);
    let database = fs::read(sandbox.database()).unwrap();
    let repository = repository.as_os_str().as_encoded_bytes();
    assert!(!database.windows(repository.len()).any(|b| b == repository));
    let database = Connection::open(sandbox.database()).unwrap();
    let path: String = database
        .query_row("SELECT last_known_path FROM environment", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(Path::new(&path), linked);
}

#[test]
fn detaching_removes_the_environment_and_nothing_else() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    fs::write(project.join("untracked"), "").unwrap();
    let other = sandbox.linked_worktree(&project, "other");
    let kept = sandbox.attach(&other, &[]);
    let before = files(&project);

    sandbox.attach(&project, &[]);
    sandbox
        .wtctl_in(&project, &["detach", "--yes"])
        .code(0)
        .stdout_eq(str![[r#"
detached [DIR]/app and removed its environment [..]

"#]])
        .stderr_eq(str![""]);

    assert_eq!(files(&project), before);
    assert!(!project.join(".wtctl").exists());
    assert_eq!(sandbox.state(&project), ("not_attached".to_owned(), None));
    assert_eq!(sandbox.unmatched(&project), json!([]));
    assert_eq!(sandbox.state(&other), attached_to(&kept));

    sandbox
        .wtctl_in(&project, &["detach"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app was not attached

"#]]);
    sandbox
        .wtctl_in(&project, &["detach", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/app","environment":null,"warnings":[],"pool":null,"hooks":[]}}

"#]]);

    let id = sandbox.attach(&project, &[]);
    let detached = sandbox.json(&project, &["detach", "--yes"]);
    assert_eq!(detached["data"]["environment"], json!(id));
}

#[test]
fn a_detach_that_was_cut_short_is_finished() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    sandbox.attach(&project, &[]);

    // Moving the folder away and back makes it look as if only the server had
    // done its part.
    let [folder, aside] = [project.join(".wtctl/local"), sandbox.path.join("aside")];
    fs::rename(&folder, &aside).unwrap();
    let copy = fs::read(aside.join("environment.json")).unwrap();
    let id = serde_json::from_slice::<Value>(&copy).unwrap()["id"].take();
    let request = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "request": "remove_environment",
        "environment": id,
    });
    sandbox.exchange(&format!("{request}\n"));
    fs::rename(&aside, &folder).unwrap();
    assert_eq!(sandbox.state(&project), ("unknown".to_owned(), None));

    let detached = sandbox.json(&project, &["detach"]);
    assert_eq!(detached["data"]["environment"], Value::Null);
    assert!(!folder.exists());
}

#[test]
fn a_branch_without_a_config_can_be_detached() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);
    sandbox.git(&project, &["switch", "--quiet", "--orphan", "empty"]);
    assert!(!project.join("wtctl.yaml").exists());

    assert_eq!(sandbox.state(&project), attached_to(&id));
    sandbox.wtctl_in(&project, &["detach", "--yes"]).code(0);
    assert!(!project.join(".wtctl").exists());
}

#[test]
fn the_status_of_one_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");

    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is not attached
run `wtctl attach` to give it an environment

"#]]);
    sandbox.attach(&project, &[]);
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]

"#]]);

    sandbox.git(&project, &["switch", "--quiet", "--detach"]);
    sandbox
        .wtctl_in(&project, &["status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/app","branch":null,"environment":"[..]","state":"attached","suspended":null,"current":true,"config":null,"pool":null,"ports":[],"leftovers":[],"resources":[],"hooks_due":[],"newer_version":null}}

"#]]);
}

#[test]
fn the_status_of_a_project() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let [free, copied, deleted] =
        ["free", "copied", "deleted"].map(|name| sandbox.linked_worktree(&project, name));
    let id = sandbox.attach(&project, &[]);
    let lost = sandbox.attach(&deleted, &[]);
    fs::create_dir_all(copied.join(".wtctl/local")).unwrap();
    let file = ".wtctl/local/environment.json";
    fs::copy(project.join(file), copied.join(file)).unwrap();
    // Git does this without `--force`, because it ignores the folder of wtctl.
    let args = ["worktree", "remove", deleted.to_str().unwrap()];
    sandbox.git(&project, &args);

    let other = sandbox.project("other");
    let other_id = sandbox.attach(&other, &[]);

    sandbox
        .wtctl_in(&free, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE[..]  BRANCH  ENVIRONMENT   LAST USED
  [DIR]/app[..]  main    [..]      less than a minute ago
  [DIR]/copied[..]  copied  copied        -
* [DIR]/free[..]  free    not attached  -

no worktree here has these environments:
  ENVIRONMENT  LAST USED               LAST KNOWN PATH
  [..]     less than a minute ago  [DIR]/deleted

"#]]);

    let worktree = |path: &Path, branch: &str, environment: Option<&str>, state: &str| {
        json!({
            "worktree": path,
            "branch": branch,
            "environment": environment,
            "state": state,
            "suspended": null,
            "current": path == free,
            "config": null,
            "pool": null,
            "last_used": null,
        })
    };
    let mut all = sandbox.json(&free, &["status", "--all"]);
    let last_used = all["data"]["unmatched"][0]["last_used"].take();
    assert!(last_used.as_str().unwrap().ends_with('Z'), "{last_used}");
    let last_used = all["data"]["worktrees"][0]["last_used"].take();
    assert!(last_used.is_string(), "{last_used}");
    assert_eq!(
        all["data"],
        json!({
            "worktrees": [
                worktree(&project, "main", Some(&id), "attached"),
                worktree(&copied, "copied", None, "copied"),
                worktree(&free, "free", None, "not_attached"),
            ],
            "unmatched": [{
                "environment": lost,
                "last_known_path": deleted,
                "last_used": null,
                "suspended": null,
            }],
        })
    );
    let others = sandbox.json(&other, &["status", "--all"]);
    assert_eq!(
        others["data"]["worktrees"][0]["environment"],
        json!(other_id)
    );
    assert_eq!(others["data"]["unmatched"], json!([]));
}

#[test]
fn one_unreadable_worktree_does_not_hide_the_others() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let broken = sandbox.linked_worktree(&project, "broken");
    let id = sandbox.attach(&project, &[]);
    fs::write(broken.join(".wtctl"), "").unwrap();

    let all = sandbox.json(&project, &["status", "--all"]);
    let worktrees = &all["data"]["worktrees"];
    assert_eq!(worktrees[0]["environment"], json!(id));
    assert_eq!(worktrees[1]["state"], "unreadable");
    assert_eq!(worktrees[1]["environment"], Value::Null);
    // The reason is told where the worktree is.
    for command in ["attach", "detach", "status"] {
        assert_eq!(
            sandbox.error(&broken, &[command]),
            "environment_file_failed"
        );
    }
}

#[test]
fn a_worktree_that_cannot_be_entered_is_still_listed() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let closed = sandbox.linked_worktree(&project, "closed");
    let replaced = sandbox.linked_worktree(&project, "replaced");
    fs::remove_dir_all(&replaced).unwrap();
    fs::write(&replaced, "").unwrap();
    fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();

    let all = sandbox.json(&project, &["status", "--all"]);

    // Otherwise the folder could not be removed.
    fs::set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
    let worktrees = all["data"]["worktrees"].as_array().unwrap();
    assert_eq!(worktrees.len(), 2, "{all}");
    assert_eq!(worktrees[1]["worktree"], json!(closed));
    assert_eq!(worktrees[1]["state"], "unreadable");
}

/// File systems of macOS refuse such a name.
#[cfg(target_os = "linux")]
#[test]
fn a_path_that_is_not_text_does_not_hide_the_others() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);
    let odd = sandbox.path.join(OsStr::from_bytes(b"odd\xff"));
    sandbox
        .command("git")
        .current_dir(&project)
        .args(["worktree", "add", "--quiet", "-b", "odd"])
        .arg(&odd)
        .assert()
        .success();

    let all = sandbox.json(&project, &["status", "--all"]);
    let worktrees = &all["data"]["worktrees"];
    assert_eq!(worktrees[0]["environment"], json!(id), "{all}");
    assert_eq!(worktrees[1]["branch"], "odd");
    assert_eq!(worktrees[1]["state"], "not_attached");
}

/// Git lists the original in its place.
#[test]
fn the_status_of_a_project_holds_the_current_copy() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let linked = sandbox.linked_worktree(&project, "linked");
    let copy = sandbox.copy(&linked);

    let all = sandbox.json(&copy, &["status", "--all"]);
    let listed = all["data"]["worktrees"].as_array().unwrap();
    let listed: Vec<_> = listed
        .iter()
        .map(|w| (w["worktree"].clone(), w["current"] == true))
        .collect();
    assert_eq!(
        listed,
        [
            (json!(project), false),
            (json!(linked), false),
            (json!(copy), true)
        ]
    );
}

/// As in a submodule, git lists the folder of the repository as a worktree.
#[test]
fn a_repository_kept_elsewhere_is_not_a_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let args = ["init", "--quiet", "--separate-git-dir", "repository", "app"];
    sandbox.git(&sandbox.path, &args);
    let project = sandbox.path.join("app");
    let config = "project: w8n3r6ty\nnamespaces: {app: {path: .}}\n";
    fs::write(project.join("wtctl.yaml"), config).unwrap();

    let all = sandbox.json(&project, &["status", "--all"]);
    let listed = all["data"]["worktrees"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{all}");
    assert_eq!(listed[0]["worktree"], json!(project));
}

#[test]
fn an_environment_without_a_worktree_shows_where_it_was() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let login = sandbox.linked_worktree(&project, "login");
    let id = sandbox.attach(&login, &[]);
    sandbox.attach(&project, &[]);
    fs::remove_dir_all(&login).unwrap();

    let set = "UPDATE environment SET last_used = unixepoch() - 3 * 86400 - 60 WHERE id = ?1";
    sandbox.database_execute(set, &id);
    sandbox
        .wtctl_in(&project, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE[..]  BRANCH  ENVIRONMENT  LAST USED
* [DIR]/app[..]  main    [..]     less than a minute ago

no worktree here has these environments:
  ENVIRONMENT  LAST USED   LAST KNOWN PATH
  [..]     3 days ago  [DIR]/login

"#]]);

    // 2026-12-18T10:04:00Z. Looking does not count as a use.
    let set = "UPDATE environment SET last_used = 1797588240 WHERE id = ?1";
    sandbox.database_execute(set, &id);
    sandbox.wtctl_in(&project, &["status", "--all"]).code(0);
    sandbox
        .wtctl_in(&project, &["status", "--all", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktrees":[{"worktree":"[DIR]/app","branch":"main","environment":"[..]","state":"attached","suspended":null,"current":true,"config":null,"pool":null,"last_used":"[..]"}],"unmatched":[{"environment":"[..]","last_known_path":"[DIR]/login","last_used":"2026-12-18T10:04:00Z","suspended":null}]}}

"#]]);

    // As for an environment recorded before the server kept either.
    let set = "UPDATE environment SET last_used = NULL, last_known_path = NULL WHERE id = ?1";
    sandbox.database_execute(set, &id);
    sandbox
        .wtctl_in(&project, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE[..]  BRANCH  ENVIRONMENT  LAST USED
* [DIR]/app[..]  main    [..]     less than a minute ago

no worktree here has these environments:
  ENVIRONMENT  LAST USED  LAST KNOWN PATH
  [..]     -          -

"#]]);
    let unmatched = sandbox.unmatched(&project);
    let nothing = json!([{
        "environment": id,
        "last_known_path": null,
        "last_used": null,
        "suspended": null,
    }]);
    assert_eq!(unmatched, nothing);
}

#[test]
fn a_worktree_that_was_moved_and_attached_again_shows_its_new_path() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    sandbox.attach(&project, &[]);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "app", "clone"]);
    let id = sandbox.attach(&sandbox.path.join("clone"), &[]);

    let moved = sandbox.path.join("moved");
    fs::rename(sandbox.path.join("clone"), &moved).unwrap();
    let again = sandbox.json(&moved, &["attach"]);
    assert_eq!(again["data"]["environment"], json!(id));
    fs::remove_dir_all(&moved).unwrap();

    let unmatched = sandbox.unmatched(&project);
    assert_eq!(unmatched[0]["environment"], json!(id));
    assert_eq!(unmatched[0]["last_known_path"], json!(moved));
}

#[test]
fn cleanup_removes_the_environment_of_a_deleted_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.repository("app", "main");
    let config =
        "project: w8n3r6ty\nnamespaces: {app: {path: ., variables: {PORT: {generate: port}}}}\n";
    fs::write(project.join("wtctl.yaml"), config).unwrap();
    sandbox.commit(&project);
    let gone = sandbox.linked_worktree(&project, "gone");
    let id = sandbox.attach(&gone, &[]);
    let status = sandbox.json(&gone, &["status"]);
    let port = status["data"]["ports"][0]["port"].to_string();
    fs::remove_dir_all(&gone).unwrap();

    sandbox
        .wtctl_in(&project, &["cleanup", "--yes", &id])
        .code(0)
        .stdout_eq(str![[r#"
removed environment [..], last known path [DIR]/gone

"#]])
        .stderr_eq(str![""]);

    assert_eq!(sandbox.unmatched(&project), json!([]));
    let database = Connection::open(sandbox.database()).unwrap();
    let kept: i64 = database
        .query_row(
            "SELECT count(*) FROM generated_value WHERE value = ?1",
            [port],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 0);
}

#[test]
fn cleanup_removes_several_environments() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let ids = ["one", "two"].map(|name| {
        let worktree = sandbox.linked_worktree(&project, name);
        let id = sandbox.attach(&worktree, &[]);
        fs::remove_dir_all(&worktree).unwrap();
        id
    });

    sandbox
        .wtctl_in(
            &project,
            &["cleanup", "--yes", &ids[1], &ids[0], &ids[1], "--json"],
        )
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"removed":["[..]","[..]"],"warnings":[]}}

"#]]);
    assert_eq!(sandbox.unmatched(&project), json!([]));
}

#[test]
fn cleanup_works_outside_a_repository() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);
    fs::remove_dir_all(&project).unwrap();
    let elsewhere = sandbox.path.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();

    let removed = sandbox.json(&elsewhere, &["cleanup", "--yes", &id]);
    assert_eq!(removed["data"]["removed"], json!([id]));

    // A second run finds nothing, and says so.
    sandbox
        .wtctl_in(&elsewhere, &["cleanup", "--yes", &id, "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"environment_not_found","message":"the server knows no environment [..]; nothing was removed","removed":[],"not_found":["[..]"]}}

"#]]);
}

#[test]
fn cleanup_works_in_a_linked_worktree_whose_repository_is_gone() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let linked = sandbox.linked_worktree(&project, "linked");
    let id = sandbox.attach(&linked, &[]);
    fs::remove_dir_all(&project).unwrap();
    let before = files(&linked);

    let removed = sandbox.json(&linked, &["cleanup", "--yes", &id]);
    assert_eq!(removed["data"]["removed"], json!([id]));
    assert_eq!(files(&linked), before);
}

#[test]
fn cleanup_works_there_with_the_words_of_a_newer_git() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let linked = sandbox.linked_worktree(&project, "linked");
    let id = sandbox.attach(&linked, &[]);
    fs::remove_dir_all(&project).unwrap();
    // What git 2.56 says. The program would otherwise be written through the link.
    let git = sandbox.bin().join("git");
    fs::remove_file(&git).unwrap();
    let message = "fatal: gitfile does not point to a valid repository: app/.git/worktrees/linked";
    write_program(&git, &format!("echo '{message}' >&2; exit 128"));

    let removed = sandbox.json(&linked, &["cleanup", "--yes", &id]);
    assert_eq!(removed["data"]["removed"], json!([id]));
}

#[test]
fn cleanup_refuses_an_environment_that_a_worktree_has() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let [kept, gone, third] =
        ["kept", "gone", "third"].map(|name| sandbox.linked_worktree(&project, name));
    let current = sandbox.attach(&project, &[]);

    sandbox
        .wtctl_in(&project, &["cleanup", &current])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[environment_attached]: [DIR]/app is attached to environment [..]; run `wtctl detach` there to remove it

"#]]);
    assert_eq!(sandbox.state(&project), attached_to(&current));

    let kept_id = sandbox.attach(&kept, &[]);
    let gone_id = sandbox.attach(&gone, &[]);
    fs::remove_dir_all(&gone).unwrap();
    let refused = sandbox.json(&third, &["cleanup", &gone_id, &kept_id]);
    assert_eq!(refused["error"]["code"], "environment_attached");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.starts_with(kept.to_str().unwrap()), "{message}");
    assert_eq!(sandbox.unmatched_ids(&third), [gone_id]);
}

#[test]
fn cleanup_removes_what_it_finds_and_names_the_rest() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let gone = sandbox.linked_worktree(&project, "gone");
    let id = sandbox.attach(&gone, &[]);
    fs::remove_dir_all(&gone).unwrap();

    let failed = sandbox.json(&project, &["cleanup", "--yes", "zz9zz9zz", &id]);
    let error = &failed["error"];
    assert_eq!(error["code"], "environment_not_found");
    assert_eq!(error["removed"], json!([id]));
    assert_eq!(error["not_found"], json!(["zz9zz9zz"]));
    assert_eq!(sandbox.unmatched(&project), json!([]));

    sandbox
        .wtctl_in(&project, &["cleanup", "zz9zz9zz", "aa1aa1aa"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[environment_not_found]: the server knows no environments zz9zz9zz, aa1aa1aa; nothing was removed

"#]]);
}

/// Records a resource whose kind no wtctl knows, as a newer one could have done.
fn record_unknown_resource(sandbox: &Sandbox, environment: &str) {
    let request = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "request": "record_resource",
        "environment": environment,
        "record": {
            "name": {"namespace": "api", "name": "dev"},
            "kind": "newer",
            "details": {"record": {"host": "db.local"}, "stands_for": {}},
            "uses": {"resources": [], "variables": []},
            "settings": {"form": 1, "hash": "a"},
        },
        "wanted": [],
        "secrets": [],
    });
    let answer = sandbox.exchange(&format!("{request}\n"));
    assert!(answer.contains("\"creating\""), "{answer}");
}

#[test]
fn a_resource_that_cannot_be_removed_is_a_warning_and_goes_with_its_environment() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");

    let id = sandbox.attach(&project, &[]);
    record_unknown_resource(&sandbox, &id);
    sandbox
        .wtctl_in(&project, &["detach", "--yes"])
        .code(0)
        .stdout_eq(str![[r#"
detached [DIR]/app and removed its environment [..]

"#]])
        .stderr_eq(str![[r#"
warning: the resource api.dev was left behind, a resource of the kind `newer` with the record {"host":"db.local"}, because this wtctl knows no kind `newer`

"#]]);
    assert_eq!(sandbox.unmatched(&project), json!([]));

    let gone = sandbox.linked_worktree(&project, "gone");
    let ids = [(); 2].map(|()| {
        let id = sandbox.attach(&gone, &[]);
        record_unknown_resource(&sandbox, &id);
        fs::remove_dir_all(gone.join(".wtctl")).unwrap();
        id
    });
    let removed = sandbox.json(&project, &["cleanup", "--yes", &ids[0]]);
    assert_eq!(removed["data"]["removed"], json!([ids[0]]));
    let warnings = removed["data"]["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0]["name"], "api.dev");

    // The document of a failure does not hold it, and nothing else knows of it.
    sandbox
        .wtctl_in(&project, &["cleanup", "--yes", &ids[1], "zz9zz9zz", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"environment_not_found","message":"the server knows no environment zz9zz9zz; removed environment [..]","removed":["[..]"],"not_found":["zz9zz9zz"]}}

"#]])
        .stderr_eq(str![[r#"
warning: the resource api.dev was left behind, [..]

"#]]);
}

/// The sandbox has no programs but git on its `PATH`.
#[test]
fn a_worktree_is_not_attached_when_the_program_of_a_resource_is_missing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.repository("app", "main");
    for (settings, message) in [
        (
            "kind: postgres",
            "there is no `psql` on the `PATH`; install the client programs of Postgres",
        ),
        (
            "kind: compose, file: compose.yaml",
            "there is no `docker` on the `PATH`; install Docker with Docker Compose",
        ),
    ] {
        let config =
            format!("project: w8n3r6ty\nnamespace: api\nresources: {{dev: {{{settings}}}}}\n");
        fs::write(project.join("wtctl.yaml"), config).unwrap();
        let expected =
            format!("error[resource_failed]: the resource api.dev cannot be created: {message}\n");
        let attach = sandbox.wtctl_in(&project, &["attach"]).code(1);
        attach.stdout_eq(str![""]).stderr_eq(expected);
        assert_eq!(sandbox.state(&project), ("not_attached".to_owned(), None));
        assert_eq!(sandbox.unmatched(&project), json!([]));
    }
}

#[test]
fn without_a_terminal_nothing_is_removed_and_the_flag_is_named() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);
    sandbox
        .wtctl_in(&project, &["detach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[no_terminal]: there is no terminal to ask on; add `--yes` to go on without a question
This would remove environment [..] of [DIR]/app

"#]]);

    record_unknown_resource(&sandbox, &id);
    sandbox
        .command(snapbox::cmd::cargo_bin!("wtctl"))
        .current_dir(&project)
        .args(["vault", "set", "STRIPE_KEY", "--environment"])
        .stdin("own")
        .assert()
        .code(0);
    sandbox
        .wtctl_in(&project, &["detach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[no_terminal]: there is no terminal to ask on; add `--yes` to go on without a question
This would remove environment [..] of [DIR]/app, with:
  api.dev     newer
  STRIPE_KEY  value of the vault for this environment

"#]]);
    assert_eq!(sandbox.state(&project), attached_to(&id));

    fs::remove_dir_all(project.join(".wtctl")).unwrap();
    sandbox
        .wtctl_in(&project, &["cleanup", "zz9zz9zz", &id])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[no_terminal]: there is no terminal to ask on; add `--yes` to go on without a question
This would remove environment [..], last known path [DIR]/app, with:
  api.dev     newer
  STRIPE_KEY  value of the vault for this environment

"#]]);
    assert_eq!(sandbox.unmatched_ids(&project), [id]);
}

#[test]
fn detach_goes_on_only_after_a_yes() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);

    let mut terminal = Terminal::run(&sandbox, &project, "detach");
    terminal.wait_for("Go on? [y/N] ");
    terminal.press("\r");
    let (status, screen) = terminal.ended();
    assert_eq!(status.code(), Some(1));
    assert!(screen.contains("error[not_confirmed]"), "{screen}");
    assert_eq!(sandbox.state(&project), attached_to(&id));

    let stdout = sandbox.path.join("stdout");
    let mut terminal = Terminal::run_into((STDOUT, &stdout), &sandbox, &project, "detach --json");
    terminal.wait_for("Go on? [y/N] ");
    terminal.press("y\r");
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    assert!(screen.starts_with(&format!("This removes environment {id} of ")));
    // It is one document, and nothing else.
    let document: Value = serde_json::from_slice(&fs::read(stdout).unwrap()).unwrap();
    assert_eq!(document["data"]["environment"], json!(id));
    assert_eq!(sandbox.state(&project), ("not_attached".to_owned(), None));
}

#[test]
fn only_an_answer_to_a_question_that_was_seen_counts() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);

    // This is typed long before wtctl can ask.
    let mut terminal = Terminal::run(&sandbox, &project, "detach");
    terminal.press("y\r");
    terminal.wait_for("Go on? [y/N] ");
    terminal.press("\r");
    let (_, screen) = terminal.ended();
    assert!(screen.contains("error[not_confirmed]"), "{screen}");

    let stderr = sandbox.path.join("stderr");
    let terminal = Terminal::run_into((STDERR, &stderr), &sandbox, &project, "detach");
    let (status, _) = terminal.ended();
    assert_eq!(status.code(), Some(1));
    let error = fs::read_to_string(stderr).unwrap();
    assert!(error.starts_with("error[no_terminal]"), "{error}");
    assert_eq!(sandbox.state(&project), attached_to(&id));
}

#[test]
fn what_changes_during_the_question_is_not_removed() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    sandbox.attach(&project, &[]);

    let mut terminal = Terminal::run(&sandbox, &project, "detach");
    terminal.wait_for("Go on? [y/N] ");
    sandbox.wtctl_in(&project, &["detach", "--yes"]).code(0);
    let new = sandbox.attach(&project, &[]);
    terminal.press("y\r");
    let (_, screen) = terminal.ended();
    assert!(screen.contains("error[not_confirmed]"), "{screen}");
    assert_eq!(sandbox.state(&project), attached_to(&new));

    // The folder of a worktree is away only for a while.
    let linked = sandbox.linked_worktree(&project, "linked");
    let id = sandbox.attach(&linked, &[]);
    let aside = sandbox.path.join("aside");
    fs::rename(&linked, &aside).unwrap();
    let mut terminal = Terminal::run(&sandbox, &project, &format!("cleanup {id}"));
    terminal.wait_for("Go on? [y/N] ");
    fs::rename(&aside, &linked).unwrap();
    terminal.press("y\r");
    let (_, screen) = terminal.ended();
    assert!(screen.contains("error[environment_attached]"), "{screen}");
    assert_eq!(sandbox.state(&linked), attached_to(&id));
}

#[test]
fn cleanup_asks_once_for_all_environments() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let ids = ["one", "two"].map(|name| {
        let worktree = sandbox.linked_worktree(&project, name);
        let id = sandbox.attach(&worktree, &[]);
        fs::remove_dir_all(&worktree).unwrap();
        id
    });

    let arguments = format!("cleanup {} {}", ids[0], ids[1]);
    let mut terminal = Terminal::run(&sandbox, &project, &arguments);
    terminal.wait_for("Go on? [y/N] ");
    terminal.press("y\r");
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    assert_eq!(screen.matches("Go on?").count(), 1, "{screen}");
    for id in &ids {
        assert!(screen.contains(&format!("This removes environment {id}, last known path ")));
    }
    assert_eq!(sandbox.unmatched(&project), json!([]));
}

#[test]
fn an_unfinished_resource_is_in_the_status_without_its_record() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let resources = || sandbox.json(&project, &["status"])["data"]["resources"].clone();
    assert_eq!(resources(), json!([]));

    let id = sandbox.attach(&project, &[]);
    record_unknown_resource(&sandbox, &id);
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]
the resource api.dev of the kind `newer` is unfinished; run `wtctl attach` to finish it

"#]]);
    let expected = json!({
        "namespace": "api", "name": "dev", "kind": "newer", "state": "unfinished",
    });
    assert_eq!(resources(), json!([expected]));
}

#[test]
fn attach_fails_at_a_resource_that_it_cannot_remove() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app");
    let id = sandbox.attach(&project, &[]);
    record_unknown_resource(&sandbox, &id);

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[resource_failed]: the resource api.dev, a resource of the kind `newer` with the record {"host":"db.local"}, cannot be removed: this wtctl knows no kind `newer`

"#]]);
    assert_eq!(sandbox.state(&project), attached_to(&id));
}

#[test]
fn cleanup_needs_an_id_and_a_server() {
    let sandbox = Sandbox::new();
    let project = sandbox.project("app");

    assert_eq!(sandbox.error(&project, &["cleanup"]), "usage");
    sandbox.wtctl_in(&project, &["cleanup"]).code(2);
    assert_eq!(
        sandbox.error(&project, &["cleanup", "k3j9x2ab"]),
        "server_not_running"
    );
}

#[test]
fn the_server_lists_the_environments_of_every_project_anywhere() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let app = sandbox.project_with_id("app", "w8n3r6ty");
    let login = sandbox.linked_worktree(&app, "login");
    let web = sandbox.project_with_id("web", "k3j9x2ab");
    let ids = [&login, &app, &web].map(|worktree| sandbox.attach(worktree, &[]));
    let elsewhere = sandbox.path.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();

    sandbox
        .wtctl_in(&elsewhere, &["server", "environments"])
        .code(0)
        .stdout_eq(str![[r#"
  PROJECT   ENVIRONMENT  LAST USED               LAST KNOWN PATH
  k3j9x2ab  [..]     less than a minute ago  [DIR]/web
  w8n3r6ty  [..]     less than a minute ago  [DIR]/app
  w8n3r6ty  [..]     less than a minute ago  [DIR]/login

remove one with: wtctl cleanup <id>

"#]])
        .stderr_eq(str![""]);

    // 2026-12-18T10:04:00Z. Looking does not count as a use.
    let database = Connection::open(sandbox.database()).unwrap();
    database
        .execute("UPDATE environment SET last_used = 1797588240", [])
        .unwrap();
    sandbox
        .wtctl_in(&elsewhere, &["server", "environments", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environments":[{"project":"k3j9x2ab","environment":"[..]","last_known_path":"[DIR]/web","last_used":"2026-12-18T10:04:00Z","suspended":null},{"project":"w8n3r6ty","environment":"[..]","last_known_path":"[DIR]/app","last_used":"2026-12-18T10:04:00Z","suspended":null},{"project":"w8n3r6ty","environment":"[..]","last_known_path":"[DIR]/login","last_used":"2026-12-18T10:04:00Z","suspended":null}]}}

"#]]);
    let listed = sandbox.json(&elsewhere, &["server", "environments"]);
    let listed = listed["data"]["environments"].as_array().unwrap().iter();
    let listed: Vec<_> = listed.map(|e| e["environment"].clone()).collect();
    assert_eq!(listed, [&ids[2], &ids[1], &ids[0]].map(|id| json!(id)));
}

#[test]
fn the_server_lists_the_environment_of_a_deleted_clone() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.project("app");
    sandbox.git(&sandbox.path, &["clone", "--quiet", "app", "clone"]);
    let clone = sandbox.path.join("clone");
    let id = sandbox.attach(&clone, &[]);
    fs::remove_dir_all(&clone).unwrap();

    let listed = sandbox.json(&sandbox.path, &["server", "environments"]);
    let listed = &listed["data"]["environments"];
    assert_eq!(listed[0]["environment"], json!(id), "{listed}");
    assert_eq!(listed[0]["last_known_path"], json!(clone));
}

#[test]
fn the_server_lists_no_environments_and_needs_to_run() {
    let sandbox = Sandbox::new();
    assert_eq!(
        sandbox.error(&sandbox.path, &["server", "environments"]),
        "server_not_running"
    );

    let _server = sandbox.serve(&[]);
    sandbox
        .wtctl_in(&sandbox.path, &["server", "environments"])
        .code(0)
        .stdout_eq(str![[r#"
the server knows no environment

"#]]);
    let listed = sandbox.json(&sandbox.path, &["server", "environments"]);
    assert_eq!(listed["data"], json!({"environments": []}));
}
