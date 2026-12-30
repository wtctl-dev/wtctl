//! What `wtctl attach` copies from the main checkout: which files the patterns of a config and
//! of `.worktreeinclude` select, and what the command says about them.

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

const CONFIG: &str = "\
project: w8n3r6ty
namespaces:
  root:
    path: .
    copy:
    - .env
    - node_modules/
    - config/
    - .claude/
    - notes.txt
    - cache/
    - '!apps/web/.env'
    - apps/web/shared
    - '*.log'
    - missing/
  web:
    path: apps/web
    copy: [dist/, .env, shared, '!node_modules/']
";

const IGNORED: &str = ".env\nnode_modules/\nconfig/secret.json\n.claude/\ndist/\nshared\n*.log\n";

impl Sandbox {
    /// Creates a repository with this config, and files that are not committed.
    fn main_checkout(&self, config: &str, untracked: &[&str]) -> PathBuf {
        let main = self.repository("app", "main");
        fs::write(main.join("wtctl.yaml"), config).unwrap();
        fs::write(main.join(".gitignore"), IGNORED).unwrap();
        write(&main, "config/app.json");
        write(&main, "apps/web/index.html");
        self.commit(&main);
        for file in untracked {
            write(&main, file);
        }
        main
    }

    fn linked_worktree(&self, repository: &Path, name: &str) -> PathBuf {
        let path = self.path.join(name);
        let args = ["worktree", "add", "--quiet", path.to_str().unwrap()];
        self.git(repository, &args);
        path
    }

    /// Attaches a worktree, and returns `data` of the document that is printed.
    fn attach(&self, worktree: &Path) -> Value {
        self.attach_with(worktree, &[])
    }

    fn attach_with(&self, worktree: &Path, args: &[&str]) -> Value {
        let output = self.command(snapbox::cmd::cargo_bin!("wtctl"));
        let output = output.current_dir(worktree).args(["attach", "--json"]);
        let output = output.args(args);
        let mut document: Value = serde_json::from_slice(&output.output().unwrap().stdout).unwrap();
        document["data"].take()
    }
}

/// Writes a file that holds its own name.
fn write(root: &Path, file: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, file).unwrap();
}

/// Each path with what lists it.
fn sources(data: &Value) -> Vec<(&str, &str)> {
    let copies = data["copies"].as_array().unwrap().iter();
    copies
        .map(|copy| {
            (
                copy["path"].as_str().unwrap(),
                copy["from"].as_str().unwrap(),
            )
        })
        .collect()
}

fn paths(data: &Value) -> Vec<&str> {
    sources(data).into_iter().map(|(path, _)| path).collect()
}

#[test]
fn the_patterns_of_each_namespace_select_what_git_ignores() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let untracked = [
        ".env",
        "notes.txt",
        "node_modules/a/index.js",
        "config/secret.json",
        "config/draft.json",
        "apps/web/.env",
        "apps/web/dist/app.js",
        "apps/web/lib/dist/lib.js",
        "apps/web/node_modules/b/index.js",
        "apps/web/shared",
        "dist/app.js",
        ".claude/settings.local.json",
        "logs/odd\nname.log",
        "cache/keep",
        "cache/junk",
    ];
    let main = sandbox.main_checkout(CONFIG, &untracked);
    // Git ignores only a part of this folder, although it calls the folder ignored.
    fs::write(main.join("cache/.gitignore"), "*\n!keep\n").unwrap();
    sandbox.linked_worktree(&main, "app/.claude/worktrees/a");
    let linked = sandbox.linked_worktree(&main, "linked");

    let data = sandbox.attach(&linked);
    assert_eq!(data["warnings"], json!([]));
    let expected = [
        (".claude", "root"),
        (".env", "root"),
        ("apps/web/.env", "web"),
        ("apps/web/dist", "web"),
        ("apps/web/lib/dist", "web"),
        ("apps/web/node_modules", "root"),
        ("apps/web/shared", "root"),
        ("cache/.gitignore", "root"),
        ("cache/junk", "root"),
        ("config/secret.json", "root"),
        ("logs/odd\nname.log", "root"),
        ("node_modules", "root"),
    ];
    assert_eq!(sources(&data), expected);

    let not_copied = [
        "notes.txt",
        "config/draft.json",
        "dist/app.js",
        "cache/keep",
    ];
    for file in untracked {
        let copy = fs::read_to_string(linked.join(file)).ok();
        let expected = (!not_copied.contains(&file)).then_some(file);
        assert_eq!(copy.as_deref(), expected, "{file}");
    }
    assert!(!linked.join(".claude/worktrees/a").exists());
    assert!(!linked.join(".wtctl/local/copies").exists());
    // `cache` has its own rules, and is copied without the file that git does not ignore.
    assert_eq!(sandbox.git(&linked, &["status", "--porcelain"]), "");
}

#[test]
fn a_folder_that_git_ignores_as_a_whole_is_copied_as_a_whole_or_not_at_all() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\n\
                  copy: [dist/, '.env*', tools/, .claude/settings.local.json, ':*']\n";
    let untracked = [
        "dist/app.js",
        "node_modules/pkg/dist/a.js",
        "node_modules/pkg/package.json",
        ".claude/settings.local.json",
        ".claude/other.json",
        "tools/new.txt",
        "tools/node_modules/a/v",
        "tools/node_modules/b/v",
        // Its path is the start of that of a folder which git ignores in part.
        ".env",
        ".env.d/keep",
        ".env.d/junk",
        // Git can take it for an instruction.
        ":(odd)",
    ];
    let main = sandbox.main_checkout(config, &untracked);
    fs::write(main.join(".git/info/exclude"), ":*\n").unwrap();
    fs::write(main.join(".env.d/.gitignore"), "*\n!keep\n").unwrap();
    let linked = sandbox.linked_worktree(&main, "linked");
    write(&linked, "tools/node_modules/a/v");

    let data = sandbox.attach(&linked);
    assert_eq!(data["warnings"], json!([]));
    let expected = [
        ".claude/settings.local.json",
        ".env",
        ".env.d/.gitignore",
        ".env.d/junk",
        ":(odd)",
        "dist",
        "tools/node_modules",
    ];
    assert_eq!(paths(&data), expected);
    assert!(!linked.join("tools/node_modules/b").exists());
}

#[test]
fn a_folder_that_ignores_itself_is_one_item() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\n\
                  copy: [.ruff_cache/, .pytest_cache/, node_modules/]\n";
    let untracked = [
        ".ruff_cache/a",
        ".ruff_cache/b/c",
        ".pytest_cache/a",
        // Git ignores everything in `old` too, but because of what is in it.
        "old/node_modules/a/index.js",
    ];
    let main = sandbox.main_checkout(config, &untracked);
    for cache in [".ruff_cache", ".pytest_cache"] {
        fs::write(main.join(cache).join(".gitignore"), "*\n").unwrap();
    }
    let linked = sandbox.linked_worktree(&main, "linked");
    write(&linked, ".pytest_cache/mine");

    let data = sandbox.attach(&linked);
    assert_eq!(data["warnings"], json!([]));
    let expected = [".pytest_cache", ".ruff_cache", "old/node_modules"];
    assert_eq!(paths(&data), expected);
    assert_eq!(data["copies"][0]["action"], "kept");
    assert!(!linked.join(".pytest_cache/a").exists());
    assert!(linked.join(".ruff_cache/b/c").exists());
}

#[test]
fn the_content_of_a_name_at_every_depth_is_not_taken_from_an_ignored_folder() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: ['**/dist/**', '!**/dist/junk']\n";
    let untracked = [
        "dist/app.js",
        "dist/junk",
        "lib/dist/lib.js",
        "node_modules/pkg/dist/a.js",
    ];
    let main = sandbox.main_checkout(config, &untracked);
    let linked = sandbox.linked_worktree(&main, "linked");

    let data = sandbox.attach(&linked);
    assert_eq!(data["warnings"], json!([]));
    assert_eq!(paths(&data), ["dist/app.js", "lib/dist/lib.js"]);
}

#[test]
fn a_pattern_that_leads_into_another_repository_is_a_warning() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\n\
                  copy: [node_modules/plug/build/, node_modules/other/]\n";
    let untracked = ["node_modules/plug/build/a", "node_modules/other/build/a"];
    let main = sandbox.main_checkout(config, &untracked);
    for clone in ["plug", "other"] {
        let folder = main.join("node_modules").join(clone);
        sandbox.git(&folder, &["init", "--quiet"]);
    }
    let linked = sandbox.linked_worktree(&main, "linked");

    let data = sandbox.attach(&linked);
    assert_eq!(paths(&data), ["node_modules/other"]);
    let expected = json!([{
        "name": "copy",
        "message": "`node_modules/plug/build/`, which root lists, selects nothing: \
                    `node_modules/plug` is a repository of its own, and can only be copied as a whole",
    }]);
    assert_eq!(data["warnings"], expected);
}

#[test]
fn nothing_is_copied_from_a_worktree_whose_repository_is_gone() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: ['.claude/worktrees/*/.env']\n";
    let main = sandbox.main_checkout(config, &[".claude/worktrees/a/.env"]);
    let link = main.join(".claude/worktrees/a/.git");
    fs::write(link, "gitdir: /nowhere/.git/worktrees/a\n").unwrap();
    let linked = sandbox.linked_worktree(&main, "linked");

    let data = sandbox.attach(&linked);
    assert_eq!(paths(&data), Vec::<&str>::new());
    assert!(!linked.join(".claude").exists());
}

#[test]
fn attach_says_what_it_copies() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [node_modules/, .env]\n";
    let main = sandbox.main_checkout(config, &[".env", "node_modules/a/index.js"]);
    let linked = sandbox.linked_worktree(&main, "linked");
    write(&linked, ".env");

    let output = sandbox.wtctl_in(&linked, &["attach"]).code(0);
    let output = output.stderr_eq(str![[r#"
copying node_modules

"#]]);
    // Whether it is cloned depends on the file system.
    output.stdout_eq(str![[r#"
attached [DIR]/linked to new environment [..]
[..] node_modules[..], which root lists

"#]]);

    sandbox
        .wtctl_in(&linked, &["attach", "--json"])
        .code(0)
        .stderr_eq(str![""])
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/linked","environment":"[..]","created":false,"config":null,"warnings":[],"resources":[],"copies":[{"path":".env","action":"kept","from":"root"},{"path":"node_modules","action":"kept","from":"root"}],"env_files":[],"hooks":[]}}

"#]]);

    // What is missing comes back, and it stays when the environment goes.
    fs::remove_dir_all(linked.join("node_modules")).unwrap();
    let data = sandbox.attach(&linked);
    assert_ne!(data["copies"][1]["action"], "kept");
    sandbox.wtctl_in(&linked, &["detach", "--yes"]).code(0);
    assert!(linked.join("node_modules/a/index.js").exists());
}

#[test]
fn something_that_cannot_be_copied_is_a_warning() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [config/, .env]\n";
    let main = sandbox.main_checkout(config, &[".env", "config/secret.json"]);
    let linked = sandbox.linked_worktree(&main, "linked");
    let outside = sandbox.path.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::remove_dir_all(linked.join("config")).unwrap();
    symlink(&outside, linked.join("config")).unwrap();

    let data = sandbox.attach(&linked);
    assert_eq!(paths(&data), [".env"]);
    let warnings = data["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0]["name"], "config/secret.json");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.ends_with("it is a symbolic link"), "{message}");
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}

/// A clone would be locked like the original, and nobody could delete the worktree.
#[cfg(target_os = "macos")]
#[test]
fn the_copy_of_a_locked_file_is_not_locked() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let file = "node_modules/a/index.js";
    let main = sandbox.main_checkout(CONFIG, &[file]);
    let worktree = sandbox.linked_worktree(&main, "linked");
    let set_flag = |flag: &str| {
        let chflags = snapbox::cmd::Command::new("/usr/bin/chflags");
        chflags.arg(flag).arg(main.join(file)).assert().success();
    };

    set_flag("uchg");
    let data = sandbox.attach(&worktree);
    // Otherwise the folder of the test could not be deleted.
    set_flag("nouchg");
    assert_eq!(data["warnings"], json!([]));
    assert_eq!(fs::read_to_string(worktree.join(file)).unwrap(), file);
    fs::remove_dir_all(&worktree).unwrap();
}

#[test]
fn copying_comes_after_the_check_of_a_resource_and_before_its_creation() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [config/, .env]\n\
                  resources: {dev: {kind: postgres}}\n";
    let main = sandbox.main_checkout(config, &[".env", "config/secret.json"]);
    let linked = sandbox.linked_worktree(&main, "linked");
    // `config/secret.json` cannot be copied to a place behind a file.
    fs::remove_dir_all(linked.join("config")).unwrap();
    write(&linked, "config");

    // The sandbox has no `psql`, which the check finds out.
    let output = sandbox.wtctl_in(&linked, &["attach"]).code(1);
    output.stderr_eq(str![[r#"
error[resource_failed]: the resource root.dev cannot be created: there is no `psql` on the `PATH`; [..]

"#]]);
    assert!(!linked.join(".env").exists());

    // This one passes the check. It then fails with what the copied file holds.
    let psql = sandbox.bin().join("psql");
    let script = "#!/bin/sh\nwhile read -r line; do case $line in\n\
        *is_superuser*) printf '%s\\n' localhost 5432 postgres 170000 on; exit;;\n\
        *ROLE*) read -r found < .env; echo \"found $found\" >&2; exit 1;;\nesac; done\n";
    fs::write(&psql, script).unwrap();
    fs::set_permissions(&psql, Permissions::from_mode(0o755)).unwrap();
    let output = sandbox.wtctl_in(&linked, &["attach"]).code(1);
    output.stderr_eq(str![[r#"
error[resource_failed]: the resource root.dev cannot be created: `psql` failed: found .env
warning: config/secret.json was not copied: [..]

"#]]);
    assert!(linked.join(".env").exists());
}

#[test]
fn there_is_nothing_to_copy_without_another_main_checkout() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [.env]\n";
    let main = sandbox.main_checkout(config, &[".env"]);
    // Git answers in another way below the root.
    let data = sandbox.attach(&main.join("apps/web"));
    assert_eq!(data["created"], true);
    assert_eq!(
        (&data["copies"], &data["warnings"]),
        (&json!([]), &json!([]))
    );

    let args = ["clone", "--quiet", "--bare", "app", "bare"];
    sandbox.git(&sandbox.path, &args);
    let linked = sandbox.linked_worktree(&sandbox.path.join("bare"), "linked");
    let output = sandbox.wtctl_in(&linked, &["attach"]).code(0);
    output.stderr_eq(str![[r#"
warning: nothing was copied: the repository has no main checkout to copy from

"#]]);
}

#[test]
fn the_file_for_every_tool_is_added_to_the_config() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [.env, b.log]\n";
    let untracked = [
        ".env",
        "a.log",
        "b.log",
        "dist/app.js",
        "node_modules/a/dist/a.js",
        "node_modules/b/dist/b.js",
    ];
    let main = sandbox.main_checkout(config, &untracked);
    let list = "# Local files\n\n.env\n*.log\n!b.log\ndist/\nnode_modules/a/dist/\n";
    fs::write(main.join(".worktreeinclude"), list).unwrap();
    sandbox.commit(&main);
    let linked = sandbox.linked_worktree(&main, "linked");

    let data = sandbox.attach(&linked);
    assert_eq!(data["warnings"], json!([]));
    let expected = [
        (".env", ".worktreeinclude"),
        ("a.log", ".worktreeinclude"),
        ("b.log", "root"),
        ("dist", ".worktreeinclude"),
        ("node_modules/a/dist", ".worktreeinclude"),
    ];
    assert_eq!(sources(&data), expected);
}

#[test]
fn the_file_for_every_tool_comes_from_where_the_config_does() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\n";
    let main = sandbox.main_checkout(config, &[".env", "a.log"]);
    fs::write(main.join(".worktreeinclude"), ".env\n").unwrap();
    sandbox.commit(&main);
    let linked = sandbox.linked_worktree(&main, "linked");
    fs::write(linked.join(".worktreeinclude"), "a.log\n").unwrap();
    sandbox.commit(&linked);

    assert_eq!(paths(&sandbox.attach(&linked)), [".env"]);
    let data = sandbox.attach_with(&linked, &["--config", "wtctl.yaml"]);
    assert_eq!(paths(&data), ["a.log"]);

    // The file alone is a reason to say that there is nothing to copy from.
    let args = ["clone", "--quiet", "--bare", "app", "bare"];
    sandbox.git(&sandbox.path, &args);
    let linked = sandbox.linked_worktree(&sandbox.path.join("bare"), "from-bare");
    let data = sandbox.attach(&linked);
    assert_eq!(data["warnings"].as_array().unwrap().len(), 1);
    assert_eq!(data["warnings"][0]["name"], "copy");
}

#[test]
fn a_file_for_every_tool_that_is_a_link_is_a_warning() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [.env]\n";
    let main = sandbox.main_checkout(config, &[".env", "a.log"]);
    write(&main, "list");
    symlink("list", main.join(".worktreeinclude")).unwrap();
    sandbox.commit(&main);
    let linked = sandbox.linked_worktree(&main, "linked");

    for (args, reason) in [
        (
            &[][..],
            "on the base branch `main`, it is a symbolic link; commit the file itself",
        ),
        (
            &["--config", "wtctl.yaml"],
            "it is a symbolic link; put the file itself there",
        ),
    ] {
        let data = sandbox.attach_with(&linked, args);
        assert_eq!(paths(&data), [".env"]);
        let expected = json!([{
            "name": ".worktreeinclude",
            "message": format!("nothing that `.worktreeinclude` lists was copied: {reason}"),
        }]);
        assert_eq!(data["warnings"], expected);
    }

    // Nothing is copied into the main checkout, so the link does not matter there.
    assert_eq!(sandbox.attach(&main)["warnings"], json!([]));
}

#[test]
fn what_one_list_selects_in_a_folder_of_another_is_copied_into_a_kept_folder() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let config = "project: w8n3r6ty\nnamespace: root\ncopy: [.claude/]\n";
    let untracked = [".claude/settings.local.json", ".claude/other.json"];
    let main = sandbox.main_checkout(config, &untracked);
    let list = ".claude/settings.local.json\n";
    fs::write(main.join(".worktreeinclude"), list).unwrap();
    sandbox.commit(&main);

    let has_folder = sandbox.linked_worktree(&main, "has-folder");
    write(&has_folder, ".claude/mine");
    let expected = [
        (".claude", "root"),
        (".claude/settings.local.json", ".worktreeinclude"),
    ];
    assert_eq!(sources(&sandbox.attach(&has_folder)), expected);
    assert!(has_folder.join(".claude/settings.local.json").exists());
    assert!(!has_folder.join(".claude/other.json").exists());

    let has_nothing = sandbox.linked_worktree(&main, "has-nothing");
    let data = sandbox.attach(&has_nothing);
    assert_eq!(sources(&data), [(".claude", "root")]);
    assert!(has_nothing.join(".claude/other.json").exists());
}
