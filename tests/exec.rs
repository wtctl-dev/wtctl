//! Running a program or a shell with the variables of a namespace.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};

use rustix::process::{Pid, Signal, kill_process};
use snapbox::cmd::{Command, cargo_bin};
use snapbox::str;

use sandbox::Sandbox;

/// The sandbox has no programs but git on its `PATH`. That the tests find the
/// others shows that a program is looked for on the `PATH` of the namespace.
const CONFIG: &str = "project: w8n3r6ty
namespaces:
  app:
    path: .
    variables: {LOG_LEVEL: debug, PATH: '/usr/bin:/bin'}
  web:
    path: apps/web
    variables: {LOG_LEVEL: info, PATH: '/usr/bin:/bin'}
";

impl Sandbox {
    /// Creates a repository with the config, and attaches it.
    fn attached(&self) -> PathBuf {
        let project = self.repository("app", "main");
        fs::write(project.join("wtctl.yaml"), CONFIG).unwrap();
        self.wtctl_in(&project, &["attach"]).code(0);
        project
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn spawn_wtctl(&self, directory: &Path, args: &[&str], output: impl Into<Stdio>) -> Child {
        std::process::Command::new(cargo_bin!("wtctl"))
            .args(args)
            .envs(self.env())
            .current_dir(directory)
            .stdin(Stdio::piped())
            .stdout(output)
            .spawn()
            .unwrap()
    }

    fn wtctl_command(&self, directory: &Path, args: &[&str]) -> Command {
        self.command(cargo_bin!("wtctl"))
            .current_dir(directory)
            .args(args)
    }
}

#[test]
fn a_program_gets_the_variables_the_folder_and_the_input() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached();
    let folder = project.join("docs");
    fs::create_dir(&folder).unwrap();

    let script = r#"echo "$LOG_LEVEL $EDITOR"; pwd; cat"#;
    sandbox
        .wtctl_command(&folder, &["exec", "sh", "-c", script])
        .env("LOG_LEVEL", "trace")
        .env("EDITOR", "vi")
        .stdin("hello\n")
        .assert()
        .code(0)
        .stdout_eq(str![[r#"
debug vi
[DIR]/app/docs
hello

"#]])
        .stderr_eq(str![""]);
}

/// What the program is told about the worktree is not for `env`, and not for env files.
#[test]
fn a_program_knows_its_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.repository("shop", "main");
    fs::write(
        project.join("wtctl.yaml"),
        "project: w8n3r6ty\nbase_branch: main\nnamespace: root\nvariables: {A: 1}\n\
         env_files: [.env]\n",
    )
    .unwrap();
    sandbox.commit(&project);
    let bare = ["clone", "--quiet", "--bare", "shop", "bare"];
    sandbox.git(&sandbox.path, &bare);
    let bare = sandbox.path.join("bare");
    for (repository, args) in [
        (&project, ["-b", "login-page", "../linked"].as_slice()),
        (&project, &["--detach", "../detached"]),
        (&bare, &["-b", "of-bare", "../of-bare"]),
    ] {
        let args = [&["worktree", "add", "--quiet"], args].concat();
        sandbox.git(repository, &args);
    }

    let shown = |folder: &str| {
        let worktree = sandbox.path.join(folder);
        sandbox.wtctl_in(&worktree, &["attach"]).code(0);
        let file = fs::read_to_string(worktree.join(".env")).unwrap();
        assert!(!file.contains("WTCTL_"), "{file}");
        let printed = sandbox.wtctl_in(&worktree, &["env"]).code(0);
        printed.stdout_eq("A=1\n");

        let script = "echo \"${#WTCTL_ENVIRONMENT} ${WTCTL_WORKTREE-none} \
                      ${WTCTL_MAIN_CHECKOUT-none} ${WTCTL_BRANCH-none}\"";
        let args = ["exec", "/bin/sh", "-c", script];
        let exec = sandbox.wtctl_command(&worktree, &args);
        // Those of the worktree that the caller is in do not count here.
        let exec = exec.env("WTCTL_BRANCH", "stray");
        let exec = exec.env("WTCTL_MAIN_CHECKOUT", "stray").assert().code(0);
        String::from_utf8(exec.get_output().stdout.clone()).unwrap()
    };
    let path = |folder: &str| sandbox.path.join(folder).display().to_string();
    let main = path("shop");
    assert_eq!(shown("shop"), format!("8 {main} {main} main\n"));
    let linked = path("linked");
    assert_eq!(shown("linked"), format!("8 {linked} {main} login-page\n"));
    let detached = path("detached");
    assert_eq!(shown("detached"), format!("8 {detached} {main} none\n"));
    let of_bare = path("of-bare");
    assert_eq!(shown("of-bare"), format!("8 {of_bare} none of-bare\n"));
}

#[test]
fn flags_after_the_program_are_not_those_of_wtctl() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached();

    for (args, expected) in [
        (
            ["exec", "printf", "%s|", "--json", "--", "-h"].as_slice(),
            "--json|--|-h|",
        ),
        (
            &["exec", "--", "printf", "%s|", "--namespace", "web", "--"],
            "--namespace|web|--|",
        ),
        (
            &["exec", "--namespace", "web", "--", "printenv", "LOG_LEVEL"],
            "info\n",
        ),
        (&["--json", "exec", "echo", "hello"], "hello\n"),
    ] {
        let output = sandbox.wtctl_in(&project, args).code(0);
        let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
        assert_eq!(printed, expected, "{args:?}");
    }

    // The format of a failure is not up to the program either.
    sandbox
        .wtctl_in(&project, &["exec", "--namspace", "web", "npm", "--json"])
        .code(2)
        .stdout_eq(str![""]);
    sandbox
        .wtctl_in(&project, &["exec", "--namespace", "web", "--json"])
        .code(2)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"the following required arguments were not provided: <PROGRAM>..."}}

"#]]);
    // Here, `exec` is the name of a variant.
    sandbox
        .wtctl_in(&project, &["exec", "--variant", "exec", "--json"])
        .code(2)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"the following required arguments were not provided: <PROGRAM>..."}}

"#]]);
    // Here, it is the name of a branch.
    sandbox
        .wtctl_in(&project, &["init", "--base-branch", "exec", "x", "--json"])
        .code(2)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"unexpected argument 'x' found"}}

"#]]);
}

#[test]
fn the_caller_sees_how_the_program_ends() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached();

    sandbox
        .wtctl_in(&project, &["exec", "sh", "-c", "exit 3"])
        .code(3)
        .stdout_eq(str![""])
        .stderr_eq(str![""]);

    // Rust programs ignore this signal, and what a process ignores is also
    // ignored by a program that takes its place.
    let script = "kill -PIPE $$; echo ignored";
    let output = sandbox.wtctl_in(&project, &["exec", "sh", "-c", script]);
    let status = output.get_output().status;
    assert_eq!(status.signal(), Some(Signal::PIPE.as_raw()));
}

#[test]
fn a_signal_reaches_the_program() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached();

    let args = ["exec", "sh", "-c", "echo $$; exec cat"];
    let mut process = sandbox.spawn_wtctl(&project, &args, Stdio::piped());
    let mut line = String::new();
    let mut output = BufReader::new(process.stdout.take().unwrap());
    output.read_line(&mut line).unwrap();
    // The program is the process that was started as wtctl.
    assert_eq!(line.trim(), process.id().to_string());

    kill_process(Pid::from_child(&process), Signal::TERM).unwrap();
    let status = process.wait().unwrap();
    assert_eq!(status.signal(), Some(Signal::TERM.as_raw()));
}

#[test]
fn a_program_that_cannot_be_started() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached();

    sandbox
        .wtctl_in(&project, &["exec", "no-such-program"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[exec_failed]: cannot run `no-such-program`: No such file or directory (os error 2)

"#]]);

    // Nobody reads what wtctl prints, which must not end it before it exits.
    let (_, closed) = std::io::pipe().unwrap();
    let args = ["--json", "exec", "no-such-program"];
    let mut process = sandbox.spawn_wtctl(&project, &args, closed);
    assert_eq!(process.wait().unwrap().code(), Some(1));
}

#[test]
fn nothing_is_run_in_a_worktree_that_is_not_attached() {
    let sandbox = Sandbox::new();
    let project = sandbox.repository("app", "main");
    fs::write(project.join("wtctl.yaml"), CONFIG).unwrap();

    sandbox
        .wtctl_in(&project, &["--json", "exec", "/usr/bin/touch", "made"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"not_attached","message":"[DIR]/app is not attached; run `wtctl attach` to give it an environment"}}

"#]]);
    assert!(!project.join("made").exists());
}

#[test]
fn the_shell_is_the_one_of_the_user() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached();
    let own = sandbox.path.join("own-shell");
    symlink("/bin/sh", &own).unwrap();

    let shell = || {
        sandbox
            .wtctl_command(&project, &["shell"])
            .stdin("echo $0 $LOG_LEVEL\n")
    };
    shell()
        .env("SHELL", &own)
        .assert()
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/own-shell debug

"#]]);
    for without in [shell().env_remove("SHELL"), shell().env("SHELL", "")] {
        without.assert().code(0).stdout_eq(str![[r#"
/bin/sh debug

"#]]);
    }
}
