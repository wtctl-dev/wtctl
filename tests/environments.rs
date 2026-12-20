//! The environment of a worktree: attaching, recognising it after the folder was
//! moved or copied, reporting on it and detaching.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

mod sandbox;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{Value, json};
use snapbox::str;

use sandbox::Sandbox;

impl Sandbox {
    /// Creates a repository with a committed config.
    fn project(&self, name: &str) -> PathBuf {
        let repository = self.repository(name, "main");
        self.wtctl_in(&repository, &["init"]).code(0);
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
{"schema_version":1,"data":{"worktree":"[DIR]/linked","environment":"[..]","created":true,"config":null}}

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

    // The bare repository is not a worktree.
    assert_eq!(
        sandbox.json(&linked, &["status", "--all"])["data"],
        json!({
            "worktrees": [{
                "worktree": linked,
                "branch": "linked",
                "environment": id,
                "state": "attached",
                "current": true,
                "config": null,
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
error[worktree_copied]: [DIR]/app.copy counts as a copy: its `.wtctl` folder was copied from another worktree, or was recreated, as by `git stash --all`; run `wtctl attach --override` to give it an environment of its own

"#]]);
    sandbox
        .wtctl_in(&copy, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app.copy (main) counts as a copy: its `.wtctl` folder was copied or recreated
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
    fs::create_dir(project.join(".wtctl")).unwrap();
    symlink(&mine, project.join(".wtctl/.gitignore")).unwrap();
    sandbox.commit(&project);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "app", "clone"]);
    let clone = sandbox.path.join("clone");

    sandbox.attach(&clone, &[]);
    assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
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
    let before = files(&project.join(".git"));

    sandbox.attach(&project, &[]);

    assert_eq!(files(&project.join(".git")), before);
    let database = fs::read(sandbox.database()).unwrap();
    let path = project.as_os_str().as_encoded_bytes();
    assert!(!database.windows(path.len()).any(|bytes| bytes == path));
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
        .wtctl_in(&project, &["detach"])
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
{"schema_version":1,"data":{"worktree":"[DIR]/app","environment":null}}

"#]]);

    let id = sandbox.attach(&project, &[]);
    let detached = sandbox.json(&project, &["detach"]);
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
    let [folder, aside] = [project.join(".wtctl"), sandbox.path.join("aside")];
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
    sandbox.wtctl_in(&project, &["detach"]).code(0);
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
{"schema_version":1,"data":{"worktree":"[DIR]/app","branch":null,"environment":"[..]","state":"attached","current":true,"config":null,"ports":[],"leftovers":[]}}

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
    fs::create_dir(copied.join(".wtctl")).unwrap();
    let file = ".wtctl/environment.json";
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
  WORKTREE[..]  BRANCH  ENVIRONMENT
  [DIR]/app[..]  main    [..]
  [DIR]/copied[..]  copied  copied
* [DIR]/free[..]  free    not attached
  no worktree here[..]  -       [..]

"#]]);

    let worktree = |path: &Path, branch: &str, environment: Option<&str>, state: &str| {
        json!({
            "worktree": path,
            "branch": branch,
            "environment": environment,
            "state": state,
            "current": path == free,
            "config": null,
        })
    };
    assert_eq!(
        sandbox.json(&free, &["status", "--all"])["data"],
        json!({
            "worktrees": [
                worktree(&project, "main", Some(&id), "attached"),
                worktree(&copied, "copied", None, "copied"),
                worktree(&free, "free", None, "not_attached"),
            ],
            "unmatched": [lost],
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
