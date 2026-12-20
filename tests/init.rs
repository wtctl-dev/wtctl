//! Creating the project config, and how a command finds the worktree it works
//! on.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use snapbox::assert::DEFAULT_ACTION_ENV;
use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use snapbox::{Assert, Redactions, str};
use tempfile::TempDir;

/// A folder for the repositories of one test.
struct Sandbox {
    _dir: TempDir,
    /// Git prints paths without links, and the folder for temporary files is
    /// behind one on macOS.
    path: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        fs::write(path.join("gitconfig"), "").unwrap();
        Self { _dir: dir, path }
    }

    /// Creates a repository without commits, whose current branch is `branch`.
    fn repository(&self, name: &str, branch: &str) -> PathBuf {
        self.git(&self.path, &["init", "--quiet", "-b", branch, name]);
        self.path.join(name)
    }

    fn commit(&self, repository: &Path) {
        self.git(repository, &["add", "--all"]);
        self.git(
            repository,
            &["commit", "--quiet", "--allow-empty", "--message", "test"],
        );
    }

    /// Runs git without the settings of the person who runs the test.
    fn git(&self, directory: &Path, args: &[&str]) -> String {
        let output = self
            .isolated(Command::new("git"))
            .envs(["GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME"].map(|name| (name, "Test")))
            .envs(["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"].map(|name| (name, "test@localhost")))
            .current_dir(directory)
            .args(args)
            .assert()
            .success();
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    }

    fn isolated(&self, command: Command) -> Command {
        let config = self.path.join("gitconfig");
        command
            .env("GIT_CONFIG_GLOBAL", &config)
            .env("GIT_CONFIG_SYSTEM", &config)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
    }

    fn wtctl(&self, directory: &Path, args: &[&str]) -> OutputAssert {
        self.prepare(Command::new(cargo_bin!("wtctl")))
            .current_dir(directory)
            .args(args)
            .assert()
    }

    /// `[DIR]` in a snapshot stands for the path of this folder.
    fn prepare(&self, command: Command) -> Command {
        let mut redactions = Redactions::new();
        redactions.insert("[DIR]", self.path.clone()).unwrap();
        self.isolated(command).with_assert(
            Assert::new()
                .action_env(DEFAULT_ACTION_ENV)
                .redact_with(redactions),
        )
    }
}

/// The value of a setting in the config of `repository`, as it is written.
fn setting(repository: &Path, name: &str) -> String {
    let config = fs::read_to_string(repository.join("wtctl.yaml")).unwrap();
    let value = config
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "));
    value.unwrap().to_owned()
}

#[test]
fn a_config_is_created() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    fs::write(repository.join("file"), "").unwrap();
    sandbox.commit(&repository);

    sandbox
        .wtctl(&repository, &["init"])
        .code(0)
        .stdout_eq(str![[r#"
created [DIR]/project/wtctl.yaml
its project ID is [..]
its base branch is main, because git knows no default branch of origin
commit the file, so that every worktree has it

"#]])
        .stderr_eq(str![""]);

    snapbox::assert_data_eq!(
        fs::read_to_string(repository.join("wtctl.yaml")).unwrap(),
        str![[r##"
# The config of wtctl, https://wtctl.dev. Commit this file.

# Identifies this project to wtctl. Do not change it.
project: [..]

# The branch that new work starts from.
base_branch: "main"

"##]]
    );
    let changes = sandbox.git(&repository, &["status", "--porcelain"]);
    assert_eq!(changes, "?? wtctl.yaml\n");
}

#[test]
fn a_config_is_created_as_json() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);

    sandbox
        .wtctl(&repository, &["init", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/project/wtctl.yaml","created":true,"project":"[..]","base_branch":"main"}}

"#]]);
}

#[test]
fn every_project_gets_an_id_of_its_own() {
    let sandbox = Sandbox::new();
    let [first, second] = ["first", "second"].map(|name| {
        let repository = sandbox.repository(name, "main");
        sandbox.wtctl(&repository, &["init"]).code(0);
        setting(&repository, "project")
    });
    assert_ne!(first, second);
}

#[test]
fn the_base_branch_can_be_given() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);
    sandbox.git(&repository, &["branch", "development"]);

    sandbox
        .wtctl(&repository, &["init", "--base-branch", "development"])
        .code(0)
        .stdout_eq(str![[r#"
created [DIR]/project/wtctl.yaml
its project ID is [..]
its base branch is development, as given
commit the file, so that every worktree has it

"#]]);
    assert_eq!(setting(&repository, "base_branch"), r#""development""#);
}

#[test]
fn the_base_branch_is_the_default_branch_of_origin() {
    let sandbox = Sandbox::new();
    let origin = sandbox.repository("origin", "master");
    sandbox.commit(&origin);
    sandbox.git(&sandbox.path, &["clone", "--quiet", "origin", "clone"]);
    let clone = sandbox.path.join("clone");
    // The branch is then only on `origin`. The other one has a name that git
    // could mistake for it.
    sandbox.git(&clone, &["branch", "--move", "work"]);
    sandbox.git(&clone, &["branch", "--no-track", "origin/master"]);

    sandbox
        .wtctl(&clone, &["init", "--base-branch", "HEAD"])
        .code(1);
    sandbox.wtctl(&clone, &["init"]).code(0).stdout_eq(str![[r#"
created [DIR]/clone/wtctl.yaml
its project ID is [..]
its base branch is master, the default branch of origin
commit the file, so that every worktree has it

"#]]);
    assert_eq!(setting(&clone, "base_branch"), r#""master""#);
}

#[test]
fn the_base_branch_has_to_exist() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "master");
    sandbox.commit(&repository);

    sandbox
        .wtctl(&repository, &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[base_branch_not_found]: there is no branch `main`, neither here nor on `origin`; set the base branch with `--base-branch <name>`

"#]]);
    // A file system that ignores case must not make these the same.
    sandbox
        .wtctl(&repository, &["init", "--base-branch", "Master"])
        .code(1);
    assert!(!repository.join("wtctl.yaml").exists());
}

/// The current branch `main` has no commits, as in a new repository. But there
/// are some, and they are on another branch.
#[test]
fn the_base_branch_has_to_exist_after_a_first_fetch() {
    let sandbox = Sandbox::new();
    let origin = sandbox.repository("origin", "master");
    sandbox.commit(&origin);
    let repository = sandbox.repository("project", "main");
    sandbox.git(
        &repository,
        &["fetch", "--quiet", "../origin", "*:refs/remotes/origin/*"],
    );

    sandbox
        .wtctl(&repository, &["init", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"base_branch_not_found","message":"there is no branch `main`, neither here nor on `origin`; set the base branch with `--base-branch <name>`"}}

"#]]);
    assert!(!repository.join("wtctl.yaml").exists());
}

#[test]
fn an_existing_config_is_left_alone() {
    for name in ["wtctl.yaml", "wtctl.yml", "wtctl.toml"] {
        let sandbox = Sandbox::new();
        let repository = sandbox.repository("project", "main");
        sandbox.commit(&repository);
        fs::write(repository.join(name), "mine").unwrap();

        let again = sandbox.wtctl(&repository, &["init"]).code(0);
        let printed = String::from_utf8_lossy(&again.get_output().stdout).into_owned();
        assert!(
            printed.ends_with(&format!("/project/{name}\n")),
            "{printed}"
        );
        sandbox
            .wtctl(&repository, &["init", "--json"])
            .code(0)
            .stdout_eq(format!(
                "{{\"schema_version\":1,\"data\":{{\"config\":\"[DIR]/project/{name}\",\"created\":false}}}}\n"
            ));
        let changes = sandbox.git(&repository, &["status", "--porcelain"]);
        assert_eq!(changes, format!("?? {name}\n"));
        assert_eq!(fs::read_to_string(repository.join(name)).unwrap(), "mine");
    }
}

#[test]
fn an_existing_config_does_not_get_another_base_branch() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);
    sandbox.git(&repository, &["branch", "development"]);
    fs::write(repository.join("wtctl.yaml"), "mine").unwrap();

    sandbox
        .wtctl(&repository, &["init", "--base-branch", "development"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_exists]: there is a config already: [DIR]/project/wtctl.yaml; edit `base_branch` in it to change the base branch

"#]]);
    let config = fs::read_to_string(repository.join("wtctl.yaml")).unwrap();
    assert_eq!(config, "mine");
}

#[test]
fn a_config_that_cannot_be_written() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    fs::set_permissions(&repository, Permissions::from_mode(0o555)).unwrap();

    let failed = sandbox.wtctl(&repository, &["init"]);

    // Otherwise the folder could not be removed.
    fs::set_permissions(&repository, Permissions::from_mode(0o755)).unwrap();
    failed.code(1).stdout_eq(str![""]).stderr_eq(str![[r#"
error[config_write_failed]: cannot create [DIR]/project/wtctl.yaml: Permission denied (os error 13)

"#]]);
    assert!(!repository.join("wtctl.yaml").exists());
}

#[test]
fn no_part_of_a_config_is_left_behind() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");

    // The file can be created, but nothing can be written to it.
    let script = "trap '' XFSZ; ulimit -f 0; exec \"$1\" init";
    sandbox
        .prepare(Command::new("sh"))
        .current_dir(&repository)
        .args(["-c", script, "sh"])
        .arg(cargo_bin!("wtctl"))
        .assert()
        .code(1)
        .stderr_eq(str![[r#"
error[config_write_failed]: cannot create [DIR]/project/wtctl.yaml: File too large (os error 27)

"#]]);
    assert!(!repository.join("wtctl.yaml").exists());
}

#[test]
fn a_command_works_on_the_worktree_around_it() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    let other = sandbox.repository("other", "main");
    let folder = repository.join("some/folder");
    fs::create_dir_all(&folder).unwrap();

    // Git sets this variable for its hooks.
    sandbox
        .prepare(Command::new(cargo_bin!("wtctl")))
        .env("GIT_DIR", other.join(".git"))
        .current_dir(&folder)
        .arg("init")
        .assert()
        .code(0);

    assert!(repository.join("wtctl.yaml").exists());
    assert!(!folder.join("wtctl.yaml").exists());
}

#[test]
fn a_command_needs_a_worktree() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.git(&sandbox.path, &["init", "--quiet", "--bare", "bare"]);

    sandbox
        .wtctl(&sandbox.path, &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[not_in_worktree]: this folder is not in a git worktree; run the command inside your project

"#]]);
    for directory in [sandbox.path.join("bare"), repository.join(".git")] {
        sandbox
            .wtctl(&directory, &["init", "--json"])
            .code(1)
            .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"not_in_worktree","message":"this folder is not in a git worktree; run the command inside your project"}}

"#]]);
    }
}

/// Git says almost the same as outside a repository.
#[test]
fn a_broken_worktree_is_not_taken_for_no_worktree() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);
    sandbox.git(&repository, &["worktree", "add", "--quiet", "../linked"]);
    fs::rename(&repository, sandbox.path.join("moved")).unwrap();

    sandbox
        .wtctl(&sandbox.path.join("linked"), &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[git_failed]: `git` said: fatal: not a git repository: [DIR]/project/.git/worktrees/linked

"#]]);
}

#[test]
fn a_command_needs_git() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");

    sandbox
        .prepare(Command::new(cargo_bin!("wtctl")))
        .env("PATH", &repository)
        .current_dir(&repository)
        .arg("init")
        .assert()
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[git_failed]: git was not found; install it, or add its folder to the PATH

"#]]);
}
