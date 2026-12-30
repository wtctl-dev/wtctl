//! The pool: how `wtctl lease` hands out a worktree with its branch and its environment, how
//! `wtctl detach` gives it back, and what `wtctl status` says about it.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;
#[expect(dead_code, reason = "each test file uses only a part of it")]
mod terminal;

use std::fs::{self, Permissions};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread;

use serde_json::{Value, json};
use snapbox::cmd::cargo_bin;
use snapbox::str;

use sandbox::{Sandbox, write_program};
use terminal::Terminal;

const CONFIG: &str = "project: w8n3r6ty\nbase_branch: main\nnamespace: root\n";

impl Sandbox {
    /// Creates a repository with a committed config that also has these lines.
    fn project(&self, settings: &str) -> PathBuf {
        let main = self.repository("shop", "main");
        fs::write(main.join("wtctl.yaml"), format!("{CONFIG}{settings}")).unwrap();
        fs::write(main.join(".gitignore"), "node_modules/\n").unwrap();
        self.commit(&main);
        main
    }

    fn json(&self, directory: &Path, args: &[&str]) -> Value {
        let output = self.command(cargo_bin!("wtctl"));
        let output = output.current_dir(directory).args(args).arg("--json");
        serde_json::from_slice(&output.output().unwrap().stdout).unwrap()
    }

    /// `data` of a command that succeeds.
    fn data(&self, directory: &Path, args: &[&str]) -> Value {
        let mut document = self.json(directory, args);
        assert!(document["data"].is_object(), "{document}");
        document["data"].take()
    }

    /// The code and the message of a command that fails.
    fn error(&self, directory: &Path, args: &[&str]) -> (String, String) {
        let document = self.json(directory, args);
        let text = |name: &str| document["error"][name].as_str().unwrap().to_owned();
        (text("code"), text("message"))
    }

    /// Leases a worktree, and returns its path.
    fn lease(&self, directory: &Path, args: &[&str]) -> PathBuf {
        let data = self.data(directory, &[&["lease"], args].concat());
        data["worktree"].as_str().unwrap().into()
    }

    fn detach(&self, worktree: &Path) -> Value {
        self.data(worktree, &["detach", "--yes"])
    }

    /// Puts a script in place of git, which can call the real one as `real`.
    fn replace_git(&self, script: &str) {
        let git = self.bin().join("git");
        // It keeps its name, because the one of macOS finds out by it which tool it is.
        let real = fs::read_link(&git).unwrap();
        // Otherwise the script would be written through the link.
        fs::remove_file(&git).unwrap();
        let real = format!("real() {{ '{}' \"$@\"; }}", real.display());
        write_program(&git, &format!("{real}\n{script}"));
    }

    /// The branch that is checked out, or nothing.
    fn branch(&self, worktree: &Path) -> String {
        let branch = self.git(worktree, &["branch", "--show-current"]);
        branch.trim_end().to_owned()
    }

    /// Writes the settings of the user.
    fn settings(&self, text: &str) {
        let folder = self.path.join("config/wtctl");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("settings.yaml"), text).unwrap();
    }

    fn commit_of(&self, repository: &Path, name: &str) -> String {
        self.git(repository, &["rev-parse", name])
    }

    /// Every branch of the repository, and every worktree with what is checked out in it.
    fn everything(&self, repository: &Path) -> [String; 2] {
        [
            self.git(repository, &["for-each-ref"]),
            self.git(repository, &["worktree", "list", "--porcelain"]),
        ]
    }

    /// How each worktree stands in the pool, after the name of its folder.
    fn pool(&self, repository: &Path) -> Value {
        let all = self.data(repository, &["status", "--all"]);
        let worktrees = all["worktrees"].as_array().unwrap().iter();
        let worktrees = worktrees.map(|worktree| {
            let path = Path::new(worktree["worktree"].as_str().unwrap());
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            (name, worktree["pool"].clone())
        });
        Value::Object(worktrees.collect())
    }
}

#[test]
fn a_worktree_is_created_with_a_branch_and_an_environment() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");

    sandbox
        .wtctl_in(&main, &["lease", "login-page", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/shop/.wtctl/local/worktrees/shop-1","environment":"[..]","created":true,"config":null,"warnings":[],"resources":[],"copies":[],"env_files":[],"hooks":[],"branch":"login-page","new_branch":true,"from":"main","new_worktree":true}}

"#]]);
    let first = main.join(".wtctl/local/worktrees/shop-1");
    assert_eq!(sandbox.branch(&first), "login-page");
    assert_eq!(sandbox.data(&first, &["status"])["state"], "attached");
    assert_eq!(sandbox.branch(&main), "main");
    for worktree in [&main, &first] {
        assert_eq!(sandbox.git(worktree, &["status", "--porcelain"]), "");
    }

    // From a linked worktree, which is itself in the pool.
    sandbox
        .wtctl_in(&first, &["lease", "fix-search"])
        .code(0)
        .stdout_eq(str![[r#"
leased the new worktree [DIR]/shop/.wtctl/local/worktrees/shop-2 on the new branch fix-search, which starts from main
attached [DIR]/shop/.wtctl/local/worktrees/shop-2 to new environment [..]

"#]])
        .stderr_eq(str![[r#"
creating the worktree [DIR]/shop/.wtctl/local/worktrees/shop-2

"#]]);
    assert_eq!(sandbox.branch(&first), "login-page");
}

#[test]
fn a_worktree_is_used_again() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let outside = sandbox.path.join("other");
    let outside = outside.to_str().unwrap();
    sandbox.git(&main, &["worktree", "add", "--quiet", outside]);

    let first = sandbox.data(&main, &["lease", "login-page"]);
    let worktree = Path::new(first["worktree"].as_str().unwrap());
    fs::create_dir(worktree.join("node_modules")).unwrap();
    fs::write(worktree.join("node_modules/a"), "a").unwrap();
    sandbox.commit(worktree);

    sandbox
        .wtctl_in(worktree, &["detach", "--yes"])
        .code(0)
        .stdout_eq(str![[r#"
detached [DIR]/shop/.wtctl/local/worktrees/shop-1 and removed its environment [..]
it is free for the next `wtctl lease`

"#]])
        .stderr_eq(str![""]);
    assert_eq!(sandbox.branch(worktree), "");
    // The branch was merged with a squash, so that no branch has its commits.
    sandbox.git(&main, &["switch", "--quiet", "login-page"]);
    sandbox.git(&main, &["switch", "--quiet", "main"]);
    sandbox.git(&main, &["branch", "--quiet", "-D", "login-page"]);
    sandbox
        .wtctl_in(worktree, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/shop/.wtctl/local/worktrees/shop-1 (no branch) is not attached
run `wtctl attach` to give it an environment
it is free, and the next `wtctl lease` can take it

"#]]);

    // The worktree that git has created is detached too, and does not belong to the pool. The
    // one that the command runs in stays as it is.
    let other = sandbox.lease(worktree, &["fix-cart"]);
    assert_eq!(other, main.join(".wtctl/local/worktrees/shop-2"));
    assert_eq!(sandbox.branch(worktree), "");

    sandbox
        .wtctl_in(&main, &["lease", "fix-search"])
        .code(0)
        .stdout_eq(str![[r#"
leased [DIR]/shop/.wtctl/local/worktrees/shop-1 on the new branch fix-search, which starts from main
attached [DIR]/shop/.wtctl/local/worktrees/shop-1 to new environment [..]

"#]]);
    assert_eq!(sandbox.branch(worktree), "fix-search");
    assert!(worktree.join("node_modules/a").exists());
    let status = sandbox.data(worktree, &["status"]);
    assert_ne!(status["environment"], first["environment"]);
    let commits = ["fix-search", "main"].map(|name| sandbox.commit_of(&main, name));
    assert_eq!(commits[0], commits[1]);
}

#[test]
fn two_leases_at_once_get_two_worktrees() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let free = sandbox.lease(&main, &["login-page"]);
    sandbox.detach(&free);

    let leased = thread::scope(|scope| {
        let leases = ["a", "b", "c", "d"].map(|branch| {
            let (sandbox, main) = (&sandbox, &main);
            scope.spawn(move || (sandbox.lease(main, &[branch]), branch))
        });
        leases.map(|lease| lease.join().unwrap())
    });

    for (worktree, branch) in &leased {
        assert_eq!(sandbox.branch(worktree), *branch);
    }
    let mut worktrees: Vec<_> = leased.iter().map(|(worktree, _)| worktree).collect();
    worktrees.sort();
    worktrees.dedup();
    assert_eq!(worktrees.len(), 4);
    assert!(worktrees.contains(&&free));
}

#[test]
fn a_branch_that_is_there_is_checked_out_as_it_is() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let origin = sandbox.project("");
    for branch in ["theirs", "release-2"] {
        sandbox.git(&origin, &["switch", "--quiet", "-c", branch]);
        sandbox.commit(&origin);
    }
    sandbox.git(&origin, &["switch", "--quiet", "main"]);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "shop", "clone"]);
    let clone = sandbox.path.join("clone");
    sandbox.git(&clone, &["switch", "--quiet", "-c", "mine"]);
    sandbox.commit(&clone);
    sandbox.git(&clone, &["switch", "--quiet", "main"]);
    // Nothing here needs the remote.
    fs::rename(&origin, sandbox.path.join("gone")).unwrap();
    let mine = sandbox.commit_of(&clone, "mine");

    let lease = sandbox.data(&clone, &["lease", "mine"]);
    assert_eq!(lease["new_branch"], false);
    assert_eq!(lease["from"], Value::Null);
    assert_eq!(sandbox.commit_of(&clone, "mine"), mine);

    let lease = sandbox.data(&clone, &["lease", "theirs"]);
    assert_eq!(lease["new_branch"], true);
    assert_eq!(lease["from"], "origin/theirs");
    let tracked = sandbox.git(&clone, &["rev-parse", "--abbrev-ref", "theirs@{upstream}"]);
    assert_eq!(tracked, "origin/theirs\n");

    let theirs = sandbox.commit_of(&clone, "origin/theirs");
    for (name, from, called) in [
        ("a", "mine", "mine"),
        ("b", "origin/theirs", "origin/theirs"),
        ("c", "release-2", "origin/release-2"),
    ] {
        let lease = sandbox.data(&clone, &["lease", name, "--from", from]);
        assert_eq!(lease["from"], called);
        let commits = [name, called].map(|name| sandbox.commit_of(&clone, name));
        assert_eq!(commits[0], commits[1]);
        let merge = format!("branch.{name}.merge");
        let settings = sandbox.git(&clone, &["config", "--list", "--local"]);
        assert!(!settings.contains(&merge), "{settings}");
    }
    assert_eq!(sandbox.commit_of(&clone, "origin/theirs"), theirs);

    // This is no name for a new branch, which would hide the one of the remote.
    let (code, message) = sandbox.error(&clone, &["lease", "origin/release-2"]);
    assert_eq!(code, "branch_exists");
    assert!(message.contains("`wtctl lease release-2`"), "{message}");
}

#[test]
fn a_lease_that_is_refused_changes_nothing() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let main = sandbox.project("");
    sandbox.git(&main, &["branch", "there"]);
    let leased = sandbox.lease(&main, &["leased"]);
    let gone = sandbox.lease(&main, &["gone"]);
    fs::remove_dir_all(&gone).unwrap();
    let before = sandbox.everything(&main);

    let leased = leased.to_str().unwrap();
    for (args, code, words) in [
        (&["login page"][..], "usage", "login page"),
        (&["@{-1}"], "usage", "@{-1}"),
        (
            &["new", "--from", "relaese-2"],
            "branch_not_found",
            "relaese-2",
        ),
        (
            &["there", "--from", "main"],
            "branch_exists",
            "leave `--from` out",
        ),
        (&["main"], "branch_in_use", main.to_str().unwrap()),
        (&["leased"], "branch_in_use", leased),
        (&["gone"], "branch_in_use", "git worktree prune"),
    ] {
        let (found, message) = sandbox.error(&main, &[&["lease"], args].concat());
        assert_eq!(found, code, "{message}");
        assert!(message.contains(words), "{message}");
        assert_eq!(sandbox.everything(&main), before, "{args:?}");
    }
    let (code, _) = sandbox.error(&main, &["lease"]);
    assert_eq!(code, "usage");

    drop(server);
    let (code, _) = sandbox.error(&main, &["lease", "new"]);
    assert_eq!(code, "server_not_running");
    assert_eq!(sandbox.everything(&main), before);
}

#[test]
fn the_config_has_to_be_on_the_base_branch() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.repository("shop", "main");
    sandbox.commit(&main);
    fs::write(main.join("wtctl.yaml"), CONFIG).unwrap();

    let (code, message) = sandbox.error(&main, &["lease", "login-page"]);
    assert_eq!(code, "config_not_found");
    assert!(message.contains("base branch `main`"), "{message}");
    assert!(message.contains("commit it there"), "{message}");
    assert!(!main.join(".wtctl").exists());

    // A worktree with a config of its own leases with that of the project.
    sandbox.commit(&main);
    let own = main.join("own.yaml");
    fs::write(&own, format!("{CONFIG}worktree_folder: ../own\n")).unwrap();
    let args = ["attach", "--config", own.to_str().unwrap()];
    sandbox.wtctl_in(&main, &args).code(0);
    let lease = sandbox.data(&main, &["lease", "login-page"]);
    assert_eq!(lease["config"], Value::Null);
    assert_eq!(
        lease["worktree"],
        json!(main.join(".wtctl/local/worktrees/shop-1"))
    );
}

/// The commands in the worktree would look for the config on `main`.
#[test]
fn a_branch_that_does_not_lead_to_the_config_is_refused() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.repository("shop", "main");
    sandbox.commit(&main);
    sandbox.git(&main, &["switch", "--quiet", "-c", "develop"]);
    let config = CONFIG.replace("main", "develop");
    fs::write(main.join("wtctl.yaml"), config).unwrap();
    sandbox.commit(&main);

    let args = ["lease", "login-page", "--from", "main"];
    let (code, message) = sandbox.error(&main, &args);
    assert_eq!(code, "config_not_found");
    assert!(message.contains("base branch `develop`"), "{message}");
    assert_eq!(sandbox.pool(&main)["shop-1"], "free");
    assert_eq!(sandbox.git(&main, &["branch", "--list", "login-page"]), "");

    sandbox.lease(&main, &["login-page"]);
}

#[test]
fn a_worktree_that_cannot_be_switched_is_passed_over() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let [no_link, locked, good] = ["a", "b", "c"].map(|branch| sandbox.lease(&main, &[branch]));
    for worktree in [&no_link, &locked, &good] {
        sandbox.detach(worktree);
    }
    // Git takes this folder for a part of the main checkout.
    fs::remove_file(no_link.join(".git")).unwrap();
    // A git that has crashed leaves this.
    let lock = sandbox.git(&locked, &["rev-parse", "--git-path", "index.lock"]);
    fs::write(locked.join(lock.trim_end()), "").unwrap();

    assert_eq!(sandbox.lease(&main, &["fix-search"]), good);
    assert_eq!(sandbox.branch(&main), "main");

    // No worktree can have this branch, and none is left behind for it.
    let before = sandbox.everything(&main);
    let (code, _) = sandbox.error(&main, &["lease", "a/b"]);
    assert_eq!(code, "git_failed");
    assert_eq!(sandbox.everything(&main), before);
}

#[test]
fn files_that_the_new_branch_does_not_ignore_are_named() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let worktree = sandbox.lease(&main, &["login-page"]);
    fs::write(worktree.join(".gitignore"), ".env\n").unwrap();
    fs::write(worktree.join(".env"), "KEY=secret\n").unwrap();
    sandbox.commit(&worktree);
    assert_eq!(sandbox.detach(&worktree)["warnings"], json!([]));

    let lease = sandbox.data(&main, &["lease", "fix-search"]);
    assert_eq!(lease["worktree"], json!(worktree));
    let message = lease["warnings"][0]["message"].as_str().unwrap();
    assert!(message.contains("such as `.env`"), "{message}");
}

#[test]
fn a_bare_repository_has_no_place_for_worktrees() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    sandbox.project("");
    sandbox.git(
        &sandbox.path,
        &["clone", "--quiet", "--bare", "shop", "bare"],
    );
    let bare = sandbox.path.join("bare");
    sandbox.git(&bare, &["worktree", "add", "--quiet", "../linked"]);

    let (code, message) = sandbox.error(&sandbox.path.join("linked"), &["lease", "a"]);
    assert_eq!(code, "no_main_checkout");
    for words in ["git worktree add", "wtctl attach"] {
        assert!(message.contains(words), "{message}");
    }
}

#[test]
fn the_config_says_where_new_worktrees_go() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let old = sandbox.lease(&main, &["a"]);
    sandbox.detach(&old);

    let config = format!("{CONFIG}worktree_folder: ../trees\n");
    fs::write(main.join("wtctl.yaml"), config).unwrap();
    sandbox.commit(&main);
    // Something is there that wtctl did not make.
    fs::create_dir_all(sandbox.path.join("trees/shop-1")).unwrap();

    assert_eq!(sandbox.lease(&main, &["b"]), old);
    let new = sandbox.lease(&main, &["c"]);
    assert_eq!(new, sandbox.path.join("trees/shop-2"));

    // Git still lists a worktree whose folder was deleted, and would refuse its path.
    fs::remove_dir_all(&new).unwrap();
    let next = sandbox.lease(&main, &["d"]);
    assert_eq!(next, sandbox.path.join("trees/shop-3"));
}

/// The sandbox has no `psql`, which shows before there is an environment to go on with.
#[test]
fn a_lease_that_fails_early_leaves_a_free_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("resources: {dev: {kind: postgres}}\n");
    sandbox.git(&main, &["branch", "there"]);

    // The second one finds the worktree of the first.
    for branch in ["login-page", "there"] {
        let (code, message) = sandbox.error(&main, &["lease", branch]);
        assert_eq!(code, "resource_failed");
        assert!(!message.contains("wtctl attach"), "{message}");
        let pool = json!({"shop": null, "shop-1": "free"});
        assert_eq!(sandbox.pool(&main), pool);
        assert_eq!(
            sandbox.branch(&main.join(".wtctl/local/worktrees/shop-1")),
            ""
        );
    }
    let branches = sandbox.git(&main, &["branch", "--format=%(refname:short)"]);
    assert!(!branches.contains("login-page"), "{branches}");
    assert!(branches.contains("there"), "{branches}");
}

#[test]
fn a_hook_of_the_repository_that_fails_leaves_no_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let hook = main.join(".git/hooks/post-checkout");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    // Git says the same when another worktree is being added. Run again after this, it would
    // only complain about what it has created.
    let script = "#!/bin/sh\necho \"fatal: failed to read $PWD/a.json\" >&2\nexit 1\n";
    fs::write(&hook, script).unwrap();
    fs::set_permissions(&hook, Permissions::from_mode(0o755)).unwrap();
    let before = sandbox.everything(&main);

    let (code, message) = sandbox.error(&main, &["lease", "login-page"]);
    assert_eq!(code, "git_failed");
    assert!(message.contains("a.json"), "{message}");
    assert_eq!(sandbox.everything(&main), before);
    assert!(!main.join(".wtctl/local/worktrees/shop-1").exists());

    // In a worktree that is there already, git has created the branch by then.
    let hook_aside = main.join("hook");
    fs::rename(&hook, &hook_aside).unwrap();
    let worktree = sandbox.lease(&main, &["a"]);
    sandbox.detach(&worktree);
    fs::rename(&hook_aside, &hook).unwrap();
    let before = sandbox.everything(&main);
    let (code, message) = sandbox.error(&main, &["lease", "login-page"]);
    assert_eq!(code, "git_failed");
    assert!(message.contains("a.json"), "{message}");
    assert_eq!(sandbox.everything(&main), before);
}

#[test]
fn a_lease_that_fails_late_can_be_gone_on_with() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("resources: {dev: {kind: postgres}}\n");
    // It answers what it is asked of the server and the user, and creates nothing.
    let psql = sandbox.bin().join("psql");
    let script = "#!/bin/sh\nwhile read -r line; do case $line in\n\
        *is_superuser*) printf '%s\\n' localhost 5432 postgres 170000 on; exit;;\n\
        *ROLE*) echo 'no more' >&2; exit 1;;\nesac; done\n";
    fs::write(&psql, script).unwrap();
    fs::set_permissions(&psql, Permissions::from_mode(0o755)).unwrap();

    sandbox
        .wtctl_in(&main, &["lease", "login-page", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"resource_failed","message":"the resource root.dev cannot be created: `psql` failed: no more; [DIR]/shop/.wtctl/local/worktrees/shop-1 is leased and on the branch `login-page`, and `wtctl attach` there goes on"}}

"#]]);
    let status = sandbox.data(&main.join(".wtctl/local/worktrees/shop-1"), &["status"]);
    assert_eq!(status["pool"], "leased");
    assert_eq!(status["branch"], "login-page");
}

/// The database passes its check, and then nothing of it can be recorded.
#[test]
fn a_lease_that_gives_the_worktree_back_removes_only_what_it_has_copied() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("copy: [.env, node_modules/]\nresources: {dev: {kind: postgres}}\n");
    // The branches do not have this yet, so git does not ignore `.env` there.
    fs::write(main.join(".gitignore"), "node_modules/\n.env\n").unwrap();
    fs::write(main.join(".env"), "A=1").unwrap();
    fs::create_dir(main.join("node_modules")).unwrap();
    fs::write(main.join("node_modules/new"), "").unwrap();
    // It works once in each command.
    let used = sandbox.path.join("used");
    let psql = sandbox.bin().join("psql");
    let script = format!(
        "#!/bin/sh\nif [ -e '{used}' ]; then echo 'no more' >&2; exit 1; fi\n: > '{used}'\n\
         printf '%s\\n' localhost 5432 postgres 170000 on\n",
        used = used.display()
    );
    fs::write(&psql, script).unwrap();
    fs::set_permissions(&psql, Permissions::from_mode(0o755)).unwrap();
    let worktree = main.join(".wtctl/local/worktrees/shop-1");
    let fail = |branch: &str| {
        let (code, message) = sandbox.error(&main, &["lease", branch]);
        assert_eq!(code, "resource_failed");
        assert!(message.ends_with("no more"), "{message}");
        fs::remove_file(&used).unwrap();
        let pool = json!({"shop": null, "shop-1": "free"});
        assert_eq!(sandbox.pool(&main), pool);
        assert!(!worktree.join(".env").exists());
    };

    fail("a");
    assert!(!worktree.join("node_modules").exists());

    fs::create_dir(worktree.join("node_modules")).unwrap();
    fs::write(worktree.join("node_modules/old"), "mine").unwrap();
    fail("b");
    let old = fs::read_to_string(worktree.join("node_modules/old")).unwrap();
    assert_eq!(old, "mine");
    assert!(!worktree.join("node_modules/new").exists());
}

#[test]
fn what_was_cut_short_is_gone_on_with() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let worktree = sandbox.lease(&main, &["a"]);

    // The server no longer knows the environment, as after half of a `detach`.
    drop(server);
    fs::remove_file(sandbox.database()).unwrap();
    let _server = sandbox.serve(&[]);
    assert_eq!(sandbox.pool(&main)["shop-1"], "leased");
    assert_eq!(sandbox.detach(&worktree)["pool"], "free");
    assert_eq!(sandbox.branch(&worktree), "");

    // It has the branch and no environment, as after half of a `lease`.
    sandbox.git(&worktree, &["switch", "--quiet", "a"]);
    let lease = sandbox.data(&main, &["lease", "a"]);
    assert_eq!(lease["worktree"], json!(worktree));
    assert_eq!(lease["new_branch"], false);
}

#[test]
fn unfinished_work_is_named_and_stays() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let worktree = sandbox.lease(&main, &["login-page"]);
    let notes = worktree.join("notes.txt");
    fs::write(&notes, "mine").unwrap();

    let mut terminal = Terminal::run(&sandbox, &worktree, "detach");
    terminal.wait_for("Go on? [y/N] ");
    terminal.press("n\r");
    let (status, screen) = terminal.ended();
    assert_eq!(status.code(), Some(1));
    for words in ["uncommitted changes, such as `notes.txt`", "not_confirmed"] {
        assert!(screen.contains(words), "{screen}");
    }
    assert_eq!(sandbox.pool(&main)["shop-1"], "leased");

    sandbox
        .wtctl_in(&worktree, &["detach", "--yes", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/shop/.wtctl/local/worktrees/shop-1","environment":"[..]","warnings":[{"name":"worktree","message":"[DIR]/shop/.wtctl/local/worktrees/shop-1 has unfinished work: uncommitted changes, such as `notes.txt`; it stays there, and `wtctl lease` does not hand the worktree out until it is committed or removed"}],"pool":"unfinished","hooks":[]}}

"#]]);
    assert_eq!(sandbox.branch(&worktree), "login-page");
    let other = sandbox.lease(&main, &["fix-search"]);
    assert_ne!(other, worktree);
    let (code, _) = sandbox.error(&main, &["lease", "login-page"]);
    assert_eq!(code, "branch_in_use");
    assert_eq!(fs::read_to_string(&notes).unwrap(), "mine");

    // The answer counts for what is there by then.
    sandbox.wtctl_in(&worktree, &["attach"]).code(0);
    let mut terminal = Terminal::run(&sandbox, &worktree, "detach");
    terminal.wait_for("Go on? [y/N] ");
    sandbox.commit(&worktree);
    terminal.press("y\r");
    let (_, screen) = terminal.ended();
    assert!(screen.contains("it is free"), "{screen}");
    assert_eq!(sandbox.lease(&main, &["fix-cart"]), worktree);
}

#[test]
fn nothing_is_removed_when_git_cannot_tell_what_there_is() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let worktree = sandbox.lease(&main, &["login-page"]);
    let index = sandbox.git(&worktree, &["rev-parse", "--git-path", "index"]);
    let index = worktree.join(index.trim_end());
    let good = fs::read(&index).unwrap();
    fs::write(&index, "damaged").unwrap();

    let (code, _) = sandbox.error(&worktree, &["detach", "--yes"]);
    assert_eq!(code, "git_failed");
    assert_eq!(sandbox.pool(&main)["shop-1"], "leased");

    fs::write(&index, good).unwrap();
    sandbox.detach(&worktree);
    fs::write(&index, "damaged").unwrap();
    assert_eq!(sandbox.pool(&main)["shop-1"], "unfinished");
    assert_ne!(sandbox.lease(&main, &["fix-search"]), worktree);
}

#[test]
fn what_a_destroy_hook_does_counts_for_the_pool() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let remove = "/bin/rm -rf node_modules notes.txt";
    write_program(&main.join(".wtctl/hooks/after-destroy/10-remove"), remove);
    sandbox.commit(&main);
    let worktree = sandbox.lease(&main, &["a"]);
    fs::create_dir(worktree.join("node_modules")).unwrap();
    fs::write(worktree.join("notes.txt"), "of an app").unwrap();

    let detached = sandbox.detach(&worktree);
    assert_eq!(detached["pool"], "free");
    assert_eq!(detached["warnings"], json!([]));
    assert_eq!(sandbox.lease(&main, &["b"]), worktree);
    assert!(!worktree.join("node_modules").exists());

    write_program(
        &worktree.join(".wtctl/hooks/before-destroy/10-write"),
        "echo > left.txt",
    );
    sandbox.commit(&worktree);
    let detached = sandbox.detach(&worktree);
    assert_eq!(detached["pool"], "unfinished");
    let message = detached["warnings"][0]["message"].as_str().unwrap();
    assert!(message.contains("`left.txt`"), "{message}");
    assert_eq!(sandbox.branch(&worktree), "b");
}

#[test]
fn detach_in_another_worktree_leaves_the_pool_and_the_branch() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let hook = main.join(".wtctl/hooks/README.md");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "mine").unwrap();
    sandbox.commit(&main);
    let worktree = sandbox.lease(&main, &["login-page"]);
    let environment = sandbox.data(&worktree, &["status"])["environment"].take();
    fs::write(worktree.join("notes.txt"), "mine").unwrap();
    sandbox.git(&main, &["worktree", "add", "--quiet", "../linked"]);
    let linked = sandbox.path.join("linked");

    for (other, branch) in [(&main, "main"), (&linked, "linked")] {
        sandbox.wtctl_in(other, &["attach"]).code(0);
        assert_eq!(sandbox.detach(other)["pool"], Value::Null);
        let status = sandbox.data(other, &["status"]);
        assert_eq!(status["state"], "not_attached");
        assert_eq!(status["branch"], branch);
        assert_eq!(sandbox.git(other, &["status", "--porcelain"]), "");
    }
    assert!(!linked.join(".wtctl/local").exists());
    assert!(hook.exists());
    let status = sandbox.data(&worktree, &["status"]);
    assert_eq!(status["environment"], environment);
    assert_eq!(
        fs::read_to_string(worktree.join("notes.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn status_says_how_each_worktree_stands_in_the_pool() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let [_, free, unfinished] = ["a", "b", "c"].map(|branch| sandbox.lease(&main, &[branch]));
    fs::write(unfinished.join("notes.txt"), "mine").unwrap();
    for worktree in [&free, &unfinished] {
        sandbox.detach(worktree);
    }

    sandbox
        .wtctl_in(&main, &["status", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
  WORKTREE [..]  BRANCH  ENVIRONMENT   LAST USED               POOL
* [DIR]/shop [..]  main    not attached  -                       -
  [DIR]/shop/.wtctl/local/worktrees/shop-1  a       [..]      less than a minute ago  leased
  [DIR]/shop/.wtctl/local/worktrees/shop-2  -       not attached  -                       free
  [DIR]/shop/.wtctl/local/worktrees/shop-3  c       not attached  -                       unfinished

"#]]);
    sandbox
        .wtctl_in(&main, &["status", "--all", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktrees":[{"worktree":"[DIR]/shop","branch":"main","environment":null,"state":"not_attached","suspended":null,"current":true,"config":null,"pool":null,"last_used":null},{"worktree":"[DIR]/shop/.wtctl/local/worktrees/shop-1","branch":"a","environment":"[..]","state":"attached","suspended":null,"current":false,"config":null,"pool":"leased","last_used":"[..]"},{"worktree":"[DIR]/shop/.wtctl/local/worktrees/shop-2","branch":null,"environment":null,"state":"not_attached","suspended":null,"current":false,"config":null,"pool":"free","last_used":null},{"worktree":"[DIR]/shop/.wtctl/local/worktrees/shop-3","branch":"c","environment":null,"state":"not_attached","suspended":null,"current":false,"config":null,"pool":"unfinished","last_used":null}],"unmatched":[]}}

"#]]);

    // Git takes it for clean, and wtctl keeps nothing of it.
    let remove = ["worktree", "remove", free.to_str().unwrap()];
    sandbox.git(&main, &remove);
    let pool = json!({"shop": null, "shop-1": "leased", "shop-3": "unfinished"});
    assert_eq!(sandbox.pool(&main), pool);
}

#[test]
fn a_full_pool_gets_no_further_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let [first, second, third] = ["a", "b", "c"].map(|branch| sandbox.lease(&main, &[branch]));

    // It is smaller than the pool by now, which stays as it is.
    sandbox.settings("pool:\n  max_size: 2\n");
    let before = sandbox.everything(&main);
    sandbox
        .wtctl_in(&main, &["lease", "fix-search"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(str![[r#"
error[pool_full]: the pool is full: `pool.max_size` in [DIR]/config/wtctl/settings.yaml is 2, and there are 3 leased, 0 free and 0 with unfinished work; `wtctl status --all` shows which is which; `wtctl detach` in a leased one gives it back

"#]]);
    assert_eq!(sandbox.everything(&main), before);

    // A free one is handed out, whatever the maximum is.
    sandbox.detach(&second);
    assert_eq!(sandbox.lease(&main, &["fix-search"]), second);

    let full = |directory: &Path, count: &str| {
        let (code, message) = sandbox.error(directory, &["lease", "fix-cart"]);
        assert_eq!(code, "pool_full");
        assert!(message.contains(count), "{message}");
        message
    };
    fs::write(third.join("new"), "").unwrap();
    sandbox.detach(&third);
    let message = full(&main, "2 leased, 0 free and 1 with unfinished work;");
    assert!(message.contains("committed to a branch"), "{message}");
    // It is no worktree any more, and git would show the main checkout there.
    fs::remove_file(third.join(".git")).unwrap();
    let message = full(
        &main,
        "2 leased, 0 free and 0 with unfinished work, and 1 that",
    );
    let path = third.to_str().unwrap();
    assert!(
        message.contains(&format!("{path} is no worktree")),
        "{message}"
    );
    // One whose folder is gone takes no space.
    fs::remove_dir_all(&third).unwrap();
    full(&main, "2 leased, 0 free and 0 with");

    sandbox.detach(&first);
    let message = full(&first, "1 leased, 1 free and 0 with");
    assert!(message.contains("the command runs in it"), "{message}");
    // Another command is about to hand it out, and git is checking the branch out.
    let lock = fs::File::open(first.join(".wtctl/local/pool.lock")).unwrap();
    lock.lock().unwrap();
    fs::write(first.join("new"), "").unwrap();
    full(&main, "2 leased, 0 free and 0 with");
    fs::remove_file(first.join("new")).unwrap();
    drop(lock);

    sandbox.settings("pool:\n  max_size: 3\n");
    sandbox.lease(&first, &["fix-cart"]);
}

#[test]
fn leases_at_once_keep_to_the_maximum() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("worktree_folder: ../trees\n");
    sandbox.settings("pool: {max_size: 3}");

    let codes = thread::scope(|scope| {
        let leases = ["a", "b", "c", "d", "e"].map(|branch| {
            let (sandbox, main) = (&sandbox, &main);
            scope.spawn(move || sandbox.json(main, &["lease", branch])["error"]["code"].take())
        });
        leases.map(|lease| lease.join().unwrap())
    });

    let refused = codes.iter().filter(|code| *code == "pool_full").count();
    let leased = codes.iter().filter(|code| code.is_null()).count();
    assert_eq!((leased, refused), (3, 2), "{codes:?}");
    let trees = sandbox.path.join("trees");
    assert_eq!(fs::read_dir(trees).unwrap().count(), 3);
}

/// Another command can add or remove a worktree at any moment, and git fails when it finds one half
/// written.
#[test]
fn a_worktree_that_is_being_added_stops_no_lease() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let entry = main.join(".git/worktrees/other");
    fs::create_dir_all(&entry).unwrap();
    fs::write(entry.join("gitdir"), "/nonexistent/.git\n").unwrap();
    fs::write(entry.join("commondir"), "").unwrap();
    // The entry is gone as soon as git has failed because of it.
    sandbox.replace_git(&format!(
        "real \"$@\"; status=$?\n\
         case \"$status $*\" in \"128 worktree list\"*) /bin/rm -r '{}';; esac\n\
         exit $status",
        entry.display()
    ));

    sandbox.lease(&main, &["fix-cart"]);
    assert!(!entry.exists(), "git could read the entry");
}

/// Git deletes the folder of a new worktree when it fails halfway, and the name is free again.
#[test]
fn a_lease_that_fails_leaves_the_worktree_of_another_alone() {
    // After the second one, git is run again as long as the folder is there.
    for words in ["could not open", "failed to read"] {
        let sandbox = Sandbox::new();
        let _server = sandbox.serve(&[]);
        let main = sandbox.project("");
        let worktree = main.join(".wtctl/local/worktrees/shop-1");
        let other = sandbox.path.join("other.json");
        // The second lease comes and goes before the first one learns that git has failed.
        sandbox.replace_git(&format!(
            "case \"$*\" in \"worktree add\"*) if ! [ -e '{other}' ]; then\n\
             /bin/rmdir '{worktree}'; '{wtctl}' lease b --json > '{other}'\n\
             echo \"fatal: {words} '.git/worktrees/shop-1/commondir'\" >&2; exit 128\n\
             fi;; esac\n\
             real \"$@\"",
            other = other.display(),
            worktree = worktree.display(),
            wtctl = cargo_bin!("wtctl").display(),
        ));

        let (code, message) = sandbox.error(&main, &["lease", "a"]);
        assert_eq!(code, "git_failed");
        assert!(message.contains(words), "{message}");

        let other: Value = serde_json::from_slice(&fs::read(other).unwrap()).unwrap();
        assert_eq!(other["data"]["worktree"], worktree.to_str().unwrap());
        assert_eq!(sandbox.branch(&worktree), "b");
        assert_eq!(sandbox.pool(&main)["shop-1"], "leased");
    }
}

/// The name of a worktree is free as soon as git has deleted it.
#[test]
fn a_lease_that_cleans_up_leaves_the_new_folder_of_another_alone() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    sandbox.git(&main, &["branch", "a"]);
    let worktree = main.join(".wtctl/local/worktrees/shop-1");
    // This stands for another lease, which has only created its folder by then.
    sandbox.replace_git(&format!(
        "real \"$@\"; status=$?\n\
         case \"$*\" in \"worktree remove\"*) /bin/mkdir '{}';; esac\n\
         exit $status",
        worktree.display()
    ));

    // Git cannot check this one out next to the branch `a`.
    let (code, _) = sandbox.error(&main, &["lease", "a/b"]);
    assert_eq!(code, "git_failed");
    fs::remove_dir(&worktree).unwrap();

    // This fails earlier, before the worktree belongs to the pool.
    let hook = main.join(".git/hooks/post-checkout");
    write_program(&hook, "exit 1");
    let (code, _) = sandbox.error(&main, &["lease", "b"]);
    assert_eq!(code, "git_failed");
    fs::remove_dir(&worktree).unwrap();
}

#[test]
fn one_of_two_leases_of_a_branch_is_told_where_it_is() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    for (branch, settings) in [("a", ""), ("b", "pool: {max_size: 9}")] {
        sandbox.settings(settings);
        let mut ends = thread::scope(|scope| {
            let leases = [(); 2].map(|()| {
                let (sandbox, main) = (&sandbox, &main);
                scope.spawn(move || sandbox.json(main, &["lease", branch]))
            });
            leases.map(|lease| lease.join().unwrap())
        });
        ends.sort_by_key(|end| end["error"].is_object());

        let [leased, refused] = ends;
        let worktree = leased["data"]["worktree"].as_str().unwrap();
        assert_eq!(refused["error"]["code"], "branch_in_use", "{refused}");
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(message.contains(worktree), "{message}");
    }
    // The other one has left no worktree behind.
    assert_eq!(sandbox.pool(&main).as_object().unwrap().len(), 3);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "snapbox cannot run a program in the background"
)]
fn a_worktree_that_is_given_back_meanwhile_is_handed_out() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    sandbox.settings("pool: {max_size: 1}");
    let only = sandbox.lease(&main, &["a"]);

    // This stands for another `lease` that is adding a worktree.
    let lock = fs::File::open(main.join(".wtctl/local/pool-growth.lock")).unwrap();
    lock.lock().unwrap();
    let mut waiting = std::process::Command::new(cargo_bin!("wtctl"))
        .args(["lease", "b"])
        .envs(sandbox.env())
        .current_dir(&main)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = String::new();
    let mut log = BufReader::new(waiting.stderr.take().unwrap());
    log.read_line(&mut said).unwrap();
    assert!(
        said.starts_with("waiting for another `wtctl lease`"),
        "{said}"
    );
    sandbox.detach(&only);
    drop(lock);

    assert!(waiting.wait().unwrap().success());
    assert_eq!(sandbox.branch(&only), "b");
}

#[test]
fn settings_that_cannot_be_used_stop_only_a_lease() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let main = sandbox.project("");
    let free = sandbox.lease(&main, &["login-page"]);
    sandbox.detach(&free);
    sandbox.settings("# mine\npool:\n  max_sise: 5\n");
    let before = sandbox.everything(&main);

    // There is a free worktree, and still it says so.
    sandbox
        .wtctl_in(&main, &["lease", "fix-search"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(str![[r#"
error[settings_invalid]: [DIR]/config/wtctl/settings.yaml:3: pool.max_sise: there is no such setting

"#]]);
    let document = sandbox.json(&main, &["lease", "fix-search"]);
    let problems = document["error"]["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{document}");
    assert_eq!(problems[0]["line"], 3);
    assert_eq!(sandbox.everything(&main), before);

    sandbox.wtctl_in(&main, &["attach"]).code(0);
    sandbox
        .wtctl_in(&main, &["exec", "git", "--version"])
        .code(0);
}
