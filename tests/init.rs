//! Creating the project config, and how a command finds the worktree it works
//! on.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use snapbox::cmd::cargo_bin;
use snapbox::str;

use sandbox::Sandbox;

/// The folders of the hooks.
const HOOKS: [&str; 4] = [
    ".wtctl/hooks/before-create",
    ".wtctl/hooks/after-create",
    ".wtctl/hooks/before-destroy",
    ".wtctl/hooks/after-destroy",
];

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
        .wtctl_in(&repository, &["init"])
        .code(0)
        .stdout_eq(str![[r#"
created [DIR]/project/wtctl.yaml
its project ID is [..]
its base branch is main, because git knows no default branch of origin
the folders of its hooks are:
  [DIR]/project/.wtctl/hooks/before-create
  [DIR]/project/.wtctl/hooks/after-create
  [DIR]/project/.wtctl/hooks/before-destroy
  [DIR]/project/.wtctl/hooks/after-destroy
commit the config and these folders; every worktree follows the config that is committed on main
added an instruction for coding agents to:
  [DIR]/project/AGENTS.md
commit it too; an agent sees it in every worktree whose branch has it
run `wtctl skill install` to teach your coding agents to use wtctl

"#]])
        .stderr_eq(str![""]);

    snapbox::assert_data_eq!(
        fs::read_to_string(repository.join("wtctl.yaml")).unwrap(),
        str![[r##"
# The config of wtctl, https://wtctl.dev. Commit this file. A change
# takes effect once it is committed on the base branch.

# Identifies this project to wtctl. Do not change it.
project: [..]

# The branch that new work starts from.
base_branch: "main"

# The namespace of the app at the root of the repository, which holds its
# environment variables. Each further app has one of its own: a file
# `wtctl.yaml` in its folder, with its own `namespace` and `variables`, and
# the folder in `include`.
namespace: root
# variables:
#   LOG_LEVEL: debug
# include:
#   - apps/web

"##]]
    );
    let changes = sandbox.git(&repository, &["status", "--porcelain", "-uall"]);
    assert_eq!(
        changes,
        "?? .wtctl/hooks/after-create/README.md\n\
         ?? .wtctl/hooks/after-destroy/README.md\n\
         ?? .wtctl/hooks/before-create/README.md\n\
         ?? .wtctl/hooks/before-destroy/README.md\n\
         ?? AGENTS.md\n\
         ?? wtctl.yaml\n"
    );
    snapbox::assert_data_eq!(
        fs::read_to_string(repository.join("AGENTS.md")).unwrap(),
        str![[r#"
<!-- wtctl:start -->
This project uses wtctl. In every worktree, run `wtctl attach` before you run, test or
migrate the app, and run those commands through `wtctl exec`. Use the wtctl skill if you have it.
<!-- wtctl:end -->

"#]]
    );
}

#[test]
fn a_clone_has_the_folders_of_the_hooks() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.wtctl_in(&repository, &["init"]).code(0);
    sandbox.commit(&repository);

    sandbox.git(&sandbox.path, &["clone", "--quiet", "project", "clone"]);

    for hook in HOOKS {
        assert!(sandbox.path.join("clone").join(hook).is_dir(), "{hook}");
    }
}

#[test]
fn a_config_is_created_as_json() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);

    sandbox
        .wtctl_in(&repository, &["init", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/project/wtctl.yaml","created":true,"project":"[..]","base_branch":"main","hook_folders":["[DIR]/project/.wtctl/hooks/before-create","[DIR]/project/.wtctl/hooks/after-create","[DIR]/project/.wtctl/hooks/before-destroy","[DIR]/project/.wtctl/hooks/after-destroy"],"agent_files":["[DIR]/project/AGENTS.md"],"warnings":[]}}

"#]]);
}

#[test]
fn every_project_gets_an_id_of_its_own() {
    let sandbox = Sandbox::new();
    let [first, second] = ["first", "second"].map(|name| {
        let repository = sandbox.repository(name, "main");
        sandbox.wtctl_in(&repository, &["init"]).code(0);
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
        .wtctl_in(&repository, &["init", "--base-branch", "development"])
        .code(0)
        .stdout_eq(str![[r#"
created [DIR]/project/wtctl.yaml
its project ID is [..]
its base branch is development, as given
the folders of its hooks are:
  [DIR]/project/.wtctl/hooks/before-create
  [DIR]/project/.wtctl/hooks/after-create
  [DIR]/project/.wtctl/hooks/before-destroy
  [DIR]/project/.wtctl/hooks/after-destroy
commit the config and these folders; every worktree follows the config that is committed on development
added an instruction for coding agents to:
  [DIR]/project/AGENTS.md
commit it too; an agent sees it in every worktree whose branch has it
run `wtctl skill install` to teach your coding agents to use wtctl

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
        .wtctl_in(&clone, &["init", "--base-branch", "HEAD"])
        .code(1);
    sandbox
        .wtctl_in(&clone, &["init"])
        .code(0)
        .stdout_eq(str![[r#"
created [DIR]/clone/wtctl.yaml
its project ID is [..]
its base branch is master, the default branch of origin
the folders of its hooks are:
  [DIR]/clone/.wtctl/hooks/before-create
  [DIR]/clone/.wtctl/hooks/after-create
  [DIR]/clone/.wtctl/hooks/before-destroy
  [DIR]/clone/.wtctl/hooks/after-destroy
commit the config and these folders; every worktree follows the config that is committed on master
added an instruction for coding agents to:
  [DIR]/clone/AGENTS.md
commit it too; an agent sees it in every worktree whose branch has it
run `wtctl skill install` to teach your coding agents to use wtctl

"#]]);
    assert_eq!(setting(&clone, "base_branch"), r#""master""#);
}

#[test]
fn the_base_branch_has_to_exist() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "master");
    sandbox.commit(&repository);

    sandbox
        .wtctl_in(&repository, &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[base_branch_not_found]: there is no branch `main`, neither here nor on `origin`; set the base branch with `--base-branch <name>`

"#]]);
    // A file system that ignores case must not make these the same.
    sandbox
        .wtctl_in(&repository, &["init", "--base-branch", "Master"])
        .code(1);
    assert!(!repository.join("wtctl.yaml").exists());
    assert!(!repository.join(".wtctl").exists());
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
        .wtctl_in(&repository, &["init", "--json"])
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

        let again = sandbox.wtctl_in(&repository, &["init"]).code(0);
        let printed = String::from_utf8_lossy(&again.get_output().stdout).into_owned();
        assert!(printed.contains(&format!("/project/{name}\n")), "{printed}");
        sandbox
            .wtctl_in(&repository, &["init", "--json"])
            .code(0)
            .stdout_eq(format!(
                "{{\"schema_version\":1,\"data\":{{\"config\":\"[DIR]/project/{name}\",\"created\":false,\
                 \"agent_files\":[],\"warnings\":[]}}}}\n"
            ));
        let changes = sandbox.git(&repository, &["status", "--porcelain"]);
        assert_eq!(changes, format!("?? AGENTS.md\n?? {name}\n"));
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
        .wtctl_in(&repository, &["init", "--base-branch", "development"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_exists]: there is a config already: [DIR]/project/wtctl.yaml; edit `base_branch` in it to change the base branch

"#]]);
    let config = fs::read_to_string(repository.join("wtctl.yaml")).unwrap();
    assert_eq!(config, "mine");
}

#[test]
fn a_config_on_the_base_branch_is_not_joined_by_another() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);
    for branch in ["old", "development"] {
        sandbox.git(&repository, &["branch", branch]);
    }
    // That wtctl cannot use it makes no difference.
    fs::write(repository.join("wtctl.yml"), "mine").unwrap();
    sandbox.commit(&repository);
    sandbox.git(&repository, &["switch", "--quiet", "old"]);

    sandbox
        .wtctl_in(&repository, &["init"])
        .code(0)
        .stdout_eq(str![[r#"
there is a config already: main:wtctl.yml
run `wtctl skill install` to teach your coding agents to use wtctl

"#]]);
    sandbox
        .wtctl_in(&repository, &["init", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"main:wtctl.yml","created":false,"agent_files":[],"warnings":[]}}

"#]]);
    sandbox
        .wtctl_in(&repository, &["init", "--base-branch", "development"])
        .code(1)
        .stderr_eq(str![[r#"
error[config_exists]: there is a config already: main:wtctl.yml; edit `base_branch` in it to change the base branch

"#]]);

    // The branch that is given can have a config when the default one has none.
    sandbox.git(&repository, &["branch", "--move", "main", "trunk"]);
    sandbox.git(&repository, &["branch", "main", "old"]);
    sandbox
        .wtctl_in(&repository, &["init", "--base-branch", "trunk"])
        .code(1);
    assert_eq!(sandbox.git(&repository, &["status", "--porcelain"]), "");
}

#[test]
fn a_config_that_cannot_be_written() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    fs::set_permissions(&repository, Permissions::from_mode(0o555)).unwrap();

    let failed = sandbox.wtctl_in(&repository, &["init"]);

    // Otherwise the folder could not be removed.
    fs::set_permissions(&repository, Permissions::from_mode(0o755)).unwrap();
    failed.code(1).stdout_eq(str![""]).stderr_eq(str![[r#"
error[config_write_failed]: cannot create [DIR]/project/.wtctl/hooks/before-create: Permission denied (os error 13)

"#]]);
    assert!(!repository.join("wtctl.yaml").exists());
}

#[test]
fn a_file_in_the_way_of_the_hooks() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    let file = repository.join(".wtctl/hooks");
    fs::create_dir(repository.join(".wtctl")).unwrap();
    fs::write(&file, "mine").unwrap();

    sandbox
        .wtctl_in(&repository, &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[config_write_failed]: cannot create [DIR]/project/.wtctl/hooks: it is not a folder

"#]]);
    assert!(!repository.join("wtctl.yaml").exists());
    assert_eq!(fs::read_to_string(&file).unwrap(), "mine");

    fs::remove_file(&file).unwrap();
    sandbox.wtctl_in(&repository, &["init"]).code(0);
    assert!(repository.join("wtctl.yaml").exists());
    for hook in HOOKS {
        assert!(repository.join(hook).is_dir(), "{hook}");
    }
}

#[test]
fn no_part_of_a_file_is_left_behind() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");

    // A file can be created, but nothing can be written to it.
    let script = "trap '' XFSZ; ulimit -f 0; exec \"$1\" init";
    let init = || {
        sandbox
            .command("/bin/sh")
            .current_dir(&repository)
            .args(["-c", script, "sh"])
            .arg(cargo_bin!("wtctl"))
            .assert()
            .code(1)
    };

    init().stderr_eq(str![[r#"
error[config_write_failed]: cannot create [DIR]/project/.wtctl/hooks/before-create/README.md: File too large (os error 27)

"#]]);
    assert_eq!(sandbox.git(&repository, &["status", "--porcelain"]), "");

    // With these there, the config is the first file to be written.
    for hook in HOOKS {
        fs::create_dir_all(repository.join(hook)).unwrap();
        fs::write(repository.join(hook).join("README.md"), "mine").unwrap();
    }
    init().stderr_eq(str![[r#"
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
        .command(cargo_bin!("wtctl"))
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
        .wtctl_in(&sandbox.path, &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[not_in_worktree]: this folder is not in a git worktree; run the command inside your project

"#]]);
    for directory in [sandbox.path.join("bare"), repository.join(".git")] {
        sandbox
            .wtctl_in(&directory, &["init", "--json"])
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

    // Each version of git says it in its own words.
    sandbox
        .wtctl_in(&sandbox.path.join("linked"), &["init"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[git_failed]: `git` said: fatal: [..]

"#]]);
}

#[test]
fn a_command_needs_git() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");

    sandbox
        .command(cargo_bin!("wtctl"))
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

#[test]
fn init_names_the_skill_until_an_agent_has_it() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    sandbox.commit(&repository);

    // The first one creates the config, and the second one finds it.
    for _ in 0..2 {
        let output = sandbox.wtctl_in(&repository, &["init"]).code(0);
        let printed = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
        assert!(printed.contains("`wtctl skill install`"), "{printed}");
        assert!(!sandbox.path.join("home").exists());
    }

    sandbox
        .wtctl(&["skill", "install", "--agents", "kiro"])
        .code(0);
    sandbox
        .wtctl_in(&repository, &["init"])
        .code(0)
        .stdout_eq(str![[r#"
there is a config already: [DIR]/project/wtctl.yaml

"#]]);
    fs::remove_file(repository.join("wtctl.yaml")).unwrap();
    let output = sandbox.wtctl_in(&repository, &["init"]).code(0);
    let printed = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
    assert!(!printed.contains("skill"), "{printed}");
}

#[test]
fn the_instruction_joins_what_a_project_has_written() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    let file = repository.join("AGENTS.md");
    let init = |args: &[&str]| sandbox.wtctl_in(&repository, &[&["init"], args].concat());
    init(&["--no-agent-instructions"]).code(0);
    assert!(!file.exists());

    // The config is there now. The instruction is still added, and what is there stays.
    fs::write(&file, "# App\n").unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o640)).unwrap();
    init(&[]).code(0).stdout_eq(str![[r#"
there is a config already: [DIR]/project/wtctl.yaml
added an instruction for coding agents to:
  [DIR]/project/AGENTS.md
commit it too; an agent sees it in every worktree whose branch has it
run `wtctl skill install` to teach your coding agents to use wtctl

"#]]);
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("# App\n\n<!-- wtctl:start -->\n"),
        "{text}"
    );
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o640);

    let edited = text.replace("This project uses wtctl.", "Ask first.");
    fs::write(&file, &edited).unwrap();
    init(&[]).code(0);
    assert_eq!(fs::read_to_string(&file).unwrap(), edited);
}

#[test]
fn an_instruction_file_that_cannot_be_changed_is_a_warning() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    let file = repository.join("AGENTS.md");
    let mine = "mine\n".repeat(200);
    fs::write(&file, &mine).unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o444)).unwrap();

    sandbox
        .wtctl_in(&repository, &["init"])
        .code(0)
        .stderr_eq(str![[r#"
warning: cannot add the instruction for coding agents to [DIR]/project/AGENTS.md: Permission denied (os error 13)

"#]]);
    assert!(repository.join("wtctl.yaml").exists());
    fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();

    // On Linux, the file can grow to 1024 bytes, which is enough for a part of the block. For a
    // file that is opened to append, macOS does not count what is in it, so nothing may be written.
    let limit = if cfg!(target_os = "macos") { 0 } else { 2 };
    let script = format!("trap '' XFSZ; ulimit -f {limit}; exec \"$1\" init --json");
    sandbox
        .command("/bin/sh")
        .current_dir(&repository)
        .args(["-c", &script, "sh"])
        .arg(cargo_bin!("wtctl"))
        .assert()
        .code(0)
        .stderr_eq(str![""])
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"config":"[DIR]/project/wtctl.yaml","created":false,"agent_files":[],"warnings":[{"name":"[DIR]/project/AGENTS.md","message":"cannot add the instruction for coding agents to [DIR]/project/AGENTS.md: File too large (os error 27)"}]}}

"#]]);
    assert_eq!(fs::read_to_string(&file).unwrap(), mine);
}

#[test]
fn an_instruction_file_that_git_ignores() {
    let sandbox = Sandbox::new();
    let repository = sandbox.repository("project", "main");
    fs::write(repository.join(".gitignore"), "AGENTS.md\nCLAUDE.md\n").unwrap();
    fs::write(repository.join("CLAUDE.md"), "mine\n").unwrap();
    sandbox
        .wtctl_in(&repository, &["init", "--no-agent-instructions"])
        .code(0);

    sandbox
        .wtctl_in(&repository, &["init"])
        .code(0)
        .stdout_eq(str![[r#"
there is a config already: [DIR]/project/wtctl.yaml
added an instruction for coding agents to:
  [DIR]/project/AGENTS.md
run `wtctl skill install` to teach your coding agents to use wtctl

"#]])
        .stderr_eq(str![[r#"
warning: git ignores [DIR]/project/AGENTS.md, so no other worktree gets the instruction in it; let git track it, and commit it

"#]]);
    // It is the file of one person, and only this worktree has it.
    let claude = fs::read_to_string(repository.join("CLAUDE.md")).unwrap();
    assert_eq!(claude, "mine\n");
}
