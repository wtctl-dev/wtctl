//! The values that a developer keeps in the vault, and the variables that refer to
//! them.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use rustix::fs::{Mode, OFlags};
use rustix::process::{Pid, Signal, ioctl_tiocsctty, kill_process, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, tcgetattr};
use serde_json::{Value, json};
use snapbox::cmd::{OutputAssert, cargo_bin};
use snapbox::str;

use sandbox::Sandbox;

/// Both apps need `STRIPE_KEY`, and only `web` needs `MAIL_TOKEN`.
const TWO_APPS: &str = "project: w8n3r6ty
namespaces:
  root:
    path: .
    variables: {STRIPE_KEY: '${vault.STRIPE_KEY}', LOG_LEVEL: debug}
  web:
    path: web
    variables:
      PAYMENT_KEY: ${vault.STRIPE_KEY}
      MAIL_URL: smtp://user:${vault.MAIL_TOKEN}@localhost
      MAIL: ${MAIL_URL}
";

impl Sandbox {
    /// Creates a repository with this config on its base branch.
    fn project(&self, name: &str, config: &str) -> PathBuf {
        let project = self.repository(name, "main");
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

    /// Runs `wtctl vault set` with this on its standard input.
    fn set(&self, project: &Path, args: &[&str], input: impl AsRef<[u8]>) -> OutputAssert {
        self.command(cargo_bin!("wtctl"))
            .current_dir(project)
            .args(["vault", "set"])
            .args(args)
            .stdin(input.as_ref().to_vec())
            .assert()
    }

    fn data(&self, folder: &Path, args: &[&str]) -> Value {
        let output = self.wtctl_in(folder, &[args, &["--json"]].concat()).code(0);
        let mut answer: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
        answer["data"].take()
    }

    /// What `wtctl env` gives as the `STRIPE_KEY` of the root.
    fn stripe_key(&self, worktree: &Path) -> Option<String> {
        let data = self.data(worktree, &["env"]);
        let variables = data["variables"].as_array().unwrap();
        let found = variables.iter().find(|v| v["name"] == "STRIPE_KEY")?;
        Some(found["value"].as_str().unwrap().to_owned())
    }
}

#[test]
fn a_value_is_stored_once_for_every_worktree() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    let linked = sandbox.linked_worktree(&project);

    // Nothing is attached yet. `echo` ends its text with a line break.
    sandbox
        .set(&project, &["STRIPE_KEY"], "sk_test_1\n")
        .code(0)
        .stdout_eq(str![[r#"
stored for project w8n3r6ty: STRIPE_KEY

"#]])
        .stderr_eq(str![""]);
    for worktree in [&project, &linked] {
        sandbox.wtctl_in(worktree, &["attach"]).code(0);
        assert_eq!(sandbox.stripe_key(worktree).unwrap(), "sk_test_1");
    }
    let web = sandbox.data(&linked, &["env", "--namespace", "web"]);
    assert_eq!(
        web["variables"],
        json!([{"name": "PAYMENT_KEY", "value": "sk_test_1"}])
    );

    // It is overwritten for everybody, and is not searched for references.
    let several_lines = "-----BEGIN KEY-----\na${LOG_LEVEL}\n\n-----END KEY-----";
    sandbox
        .set(
            &linked,
            &["STRIPE_KEY", "--json"],
            format!("{several_lines}\r\n"),
        )
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"project":"w8n3r6ty","stored":["STRIPE_KEY"]}}

"#]]);
    for worktree in [&project, &linked] {
        assert_eq!(sandbox.stripe_key(worktree).unwrap(), several_lines);
        sandbox.wtctl_in(worktree, &["detach"]).code(0);
    }
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    assert_eq!(sandbox.stripe_key(&project).unwrap(), several_lines);

    let other = sandbox.project("other", &TWO_APPS.replace("w8n3r6ty", "k7m2x9qd"));
    sandbox.wtctl_in(&other, &["attach"]).code(0);
    assert_eq!(sandbox.stripe_key(&other), None);
}

#[test]
fn a_value_that_the_vault_does_not_take_changes_nothing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    sandbox.wtctl_in(&project, &["attach"]).code(0);
    let longest = "k".repeat(65_536);
    let with_break = format!("{longest}\n");
    sandbox.set(&project, &["STRIPE_KEY"], with_break).code(0);

    let too_long = format!("{longest}k\n");
    for (input, reason) in [
        (b"".as_slice(), "it is empty"),
        (b"\n", "it is empty"),
        (b"caf\xe9", "it is not valid UTF-8"),
        (
            b"caf\0",
            "it holds a NUL character, which no environment variable can",
        ),
        (too_long.as_bytes(), "it is longer than 65536 bytes"),
    ] {
        sandbox
            .set(&project, &["STRIPE_KEY"], input)
            .code(1)
            .stdout_eq(str![""])
            .stderr_eq(format!(
                "error[vault_value_invalid]: the value for STRIPE_KEY was not stored: {reason}\n"
            ));
    }
    assert_eq!(sandbox.stripe_key(&project).unwrap(), longest);

    // An argument that is wrong can be the secret, so the message does not quote it.
    for args in [["sk-test-1"].as_slice(), &["STRIPE_KEY", "sk-test-1"]] {
        sandbox
            .set(&project, args, "a")
            .code(2)
            .stdout_eq(str![""])
            .stderr_eq(str![[r#"
error[usage]: `wtctl vault set` takes only the name of a value, and asks for the value itself or reads it from standard input; the name of a value holds only letters, digits and underscores, and does not start with a digit

Usage: wtctl vault set [OPTIONS] [NAME]

For more information, try '--help'.

"#]]);
    }
    let listed = sandbox.data(&project, &["vault", "list"]);
    assert_eq!(listed["values"].as_array().unwrap().len(), 2, "{listed}");
}

#[test]
fn the_values_are_listed_and_removed() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    for name in ["STRIPE_KEY", "OLD_KEY"] {
        sandbox.set(&project, &[name], "sk_test_1").code(0);
    }

    sandbox
        .wtctl_in(&project, &["vault", "list"])
        .code(0)
        .stdout_eq(str![[r#"
  NAME        STATE    USED BY THE CONFIG
  MAIL_TOKEN  missing  yes
  OLD_KEY     stored   no
  STRIPE_KEY  stored   yes

store what is missing with: wtctl vault set

"#]]);
    for expected in [
        str![[r#"
removed the value OLD_KEY of project w8n3r6ty

"#]],
        str![[r#"
the vault has no value OLD_KEY for project w8n3r6ty

"#]],
    ] {
        sandbox
            .wtctl_in(&project, &["vault", "remove", "OLD_KEY"])
            .code(0)
            .stdout_eq(expected);
    }
    sandbox
        .wtctl_in(&project, &["vault", "remove", "OLD_KEY", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"project":"w8n3r6ty","name":"OLD_KEY","removed":false}}

"#]]);

    sandbox.wtctl(&["server", "stop"]).code(0);
    server.exited();
    fs::remove_file(sandbox.key()).unwrap();
    let _server = sandbox.serve(&[]);
    sandbox.set(&project, &["OLD_KEY"], "sk_test_1").code(0);
    sandbox
        .wtctl_in(&project, &["vault", "list"])
        .code(0)
        .stdout_eq(str![[r#"
  NAME        STATE                USED BY THE CONFIG
  MAIL_TOKEN  missing              yes
  OLD_KEY     stored               no
  STRIPE_KEY  cannot be decrypted  yes

store what is missing with: wtctl vault set

"#]]);
    sandbox
        .wtctl_in(&project, &["vault", "list", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"project":"w8n3r6ty","values":[{"name":"MAIL_TOKEN","state":"missing","used":true},{"name":"OLD_KEY","state":"stored","used":false},{"name":"STRIPE_KEY","state":"unreadable","used":true}]}}

"#]]);
}

#[test]
fn a_value_that_is_missing_is_a_warning() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    // Nobody is told about `web`, because only the root is used.
    sandbox
        .command(cargo_bin!("wtctl"))
        .current_dir(&project)
        .env("STRIPE_KEY", "production")
        .args(["exec", "/bin/sh", "-c", "echo ${STRIPE_KEY-none}"])
        .assert()
        .code(0)
        .stdout_eq(str![[r#"
none

"#]])
        .stderr_eq(str![[r#"
warning: root.STRIPE_KEY is not set, because the vault has no value STRIPE_KEY; store it with `wtctl vault set STRIPE_KEY`

"#]]);

    sandbox.set(&project, &["STRIPE_KEY"], "sk_test_1").code(0);
    sandbox
        .wtctl_in(&project, &["env", "--namespace", "web", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environment":"[..]","namespace":"web","variables":[{"name":"PAYMENT_KEY","value":"sk_test_1"}],"warnings":[{"name":"MAIL","message":"web.MAIL is not set, because the vault has no value MAIL_TOKEN; store it with `wtctl vault set MAIL_TOKEN`"},{"name":"MAIL_URL","message":"web.MAIL_URL is not set, because the vault has no value MAIL_TOKEN; store it with `wtctl vault set MAIL_TOKEN`"}]}}

"#]])
        .stderr_eq(str![""]);

    sandbox.wtctl(&["server", "stop"]).code(0);
    server.exited();
    fs::remove_file(sandbox.key()).unwrap();
    let _server = sandbox.serve(&[]);
    sandbox
        .wtctl_in(&project, &["env"])
        .code(0)
        .stdout_eq(str![[r#"
LOG_LEVEL=debug

"#]])
        .stderr_eq(str![[r#"
warning: root.STRIPE_KEY is not set, because the vault cannot decrypt its value STRIPE_KEY; store it again with `wtctl vault set STRIPE_KEY`

"#]]);
}

#[test]
fn attach_warns_once_about_each_value_that_is_missing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    let linked = sandbox.linked_worktree(&project);

    sandbox
        .wtctl_in(&project, &["attach"])
        .code(0)
        .stdout_eq(str![[r#"
attached [DIR]/app to new environment [..]

"#]])
        .stderr_eq(str![[r#"
warning: the vault has no value MAIL_TOKEN; store it with `wtctl vault set MAIL_TOKEN`
warning: the vault has no value STRIPE_KEY; store it with `wtctl vault set STRIPE_KEY`

"#]]);
    sandbox
        .wtctl_in(&linked, &["attach", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/linked","environment":"[..]","created":true,"config":null,"warnings":[{"name":"MAIL_TOKEN","message":"the vault has no value MAIL_TOKEN; store it with `wtctl vault set MAIL_TOKEN`"},{"name":"STRIPE_KEY","message":"the vault has no value STRIPE_KEY; store it with `wtctl vault set STRIPE_KEY`"}]}}

"#]])
        .stderr_eq(str![""]);

    sandbox.set(&project, &["STRIPE_KEY"], "sk_test_1").code(0);
    sandbox
        .wtctl_in(&project, &["attach"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app is already attached to environment [..]

"#]])
        .stderr_eq(str![[r#"
warning: the vault has no value MAIL_TOKEN; store it with `wtctl vault set MAIL_TOKEN`

"#]]);
    sandbox
        .wtctl_in(&linked, &["attach", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"worktree":"[DIR]/linked","environment":"[..]","created":false,"config":null,"warnings":[{"name":"MAIL_TOKEN","message":"the vault has no value MAIL_TOKEN; store it with `wtctl vault set MAIL_TOKEN`"}]}}

"#]]);
}

#[test]
fn everything_that_is_missing_needs_a_terminal() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);

    sandbox
        .set(&project, &[], "sk_test_1")
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[no_terminal]: there is no terminal to ask for the values that the vault does not have: MAIL_TOKEN, STRIPE_KEY; run `wtctl vault set` in a terminal, or store each of them from standard input, as in `<command> | wtctl vault set MAIL_TOKEN`

"#]]);
    for name in ["STRIPE_KEY", "MAIL_TOKEN"] {
        sandbox.set(&project, &[name], "sk_test_1").code(0);
    }
    sandbox.set(&project, &[], "").code(0).stdout_eq(str![[r#"
nothing is missing: the vault has every value that the config of project w8n3r6ty refers to

"#]]);
}

#[test]
fn the_commands_need_a_worktree_and_a_server() {
    let sandbox = Sandbox::new();
    let project = sandbox.project("app", TWO_APPS);
    for (folder, code) in [
        (&sandbox.path, "not_in_worktree"),
        (&project, "server_not_running"),
    ] {
        for command in [["list"].as_slice(), &["set", "A"], &["remove", "A"]] {
            let args = [&["vault"], command, &["--json"]].concat();
            let output = sandbox
                .command(cargo_bin!("wtctl"))
                .current_dir(folder)
                .args(args)
                .stdin("a")
                .assert()
                .code(1);
            let answer: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
            assert_eq!(answer["error"]["code"], code, "{command:?}");
        }
    }
}

/// wtctl in a terminal, as a person would use it.
struct Terminal {
    /// The side of the person.
    person: File,
    /// The side of the program. It stays open, so that the settings can be looked at
    /// after the program has ended.
    program: OwnedFd,
    child: Child,
    output: Receiver<Vec<u8>>,
    screen: String,
}

/// Tells the test below which terminal to use.
const TERMINAL: &str = "WTCTL_TEST_TERMINAL";
const ARGUMENTS: &str = "WTCTL_TEST_ARGUMENTS";

/// It is no test. Only a process that leads a session of its own can take over a
/// terminal, and nothing but the process itself can start one. So this file runs
/// itself again to become wtctl in a terminal.
#[test]
#[ignore = "the tests of the terminal run it"]
#[expect(
    clippy::disallowed_methods,
    reason = "snapbox cannot put a program in the place of this one"
)]
fn become_wtctl_in_a_terminal() {
    let (Ok(terminal), Ok(arguments)) = (std::env::var(TERMINAL), std::env::var(ARGUMENTS)) else {
        return;
    };
    setsid().unwrap();
    let terminal = File::options()
        .read(true)
        .write(true)
        .open(terminal)
        .unwrap();
    ioctl_tiocsctty(&terminal).unwrap();
    let error = Command::new(cargo_bin!("wtctl"))
        .args(arguments.split_whitespace())
        .stdin(terminal.try_clone().unwrap())
        .stdout(terminal.try_clone().unwrap())
        .stderr(terminal)
        .exec();
    panic!("{error}");
}

impl Terminal {
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn run(sandbox: &Sandbox, project: &Path, arguments: &str) -> Self {
        let person = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&person).unwrap();
        unlockpt(&person).unwrap();
        let name = ptsname(&person, Vec::new()).unwrap();
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let program = rustix::fs::open(&name, flags, Mode::empty()).unwrap();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "become_wtctl_in_a_terminal"])
            .envs(sandbox.env())
            .env(TERMINAL, name.to_str().unwrap())
            .env(ARGUMENTS, arguments)
            .current_dir(project)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();

        let person = File::from(person);
        let mut reader = person.try_clone().unwrap();
        let (sender, output) = channel();
        thread::spawn(move || {
            let mut chunk = [0; 1024];
            // Reading fails once no program has the terminal open.
            while let Ok(count @ 1..) = reader.read(&mut chunk) {
                if sender.send(chunk[..count].to_vec()).is_err() {
                    break;
                }
            }
        });
        Self {
            person,
            program,
            child,
            output,
            screen: String::new(),
        }
    }

    fn is_showing(&self) -> bool {
        let modes = tcgetattr(&self.program).unwrap().local_modes;
        let set = LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG | LocalModes::IEXTEN;
        modes.contains(set)
    }

    /// Waits until `text` is on the screen.
    fn wait_for(&mut self, text: &str) {
        while !self.screen.contains(text) {
            let more = self.output.recv_timeout(Duration::from_secs(10));
            let more = more.unwrap_or_else(|_| panic!("no {text:?} in {:?}", self.screen));
            self.screen.push_str(&String::from_utf8(more).unwrap());
        }
    }

    /// Waits for the question about a value, and then types.
    fn answer(&mut self, name: &str, keys: &str) {
        self.wait_for(&format!("value for {name}"));
        assert!(!self.is_showing());
        self.person.write_all(keys.as_bytes()).unwrap();
    }

    /// Waits for wtctl to end, and returns how it did and all that was on the screen.
    fn ended(mut self) -> (ExitStatus, String) {
        let status = self.child.wait().unwrap();
        assert!(self.is_showing());
        drop(self.program);
        self.screen.extend(
            self.output
                .iter()
                .map(|more| String::from_utf8(more).unwrap()),
        );
        (status, self.screen)
    }
}

#[test]
fn a_value_is_typed_without_being_shown() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    sandbox.wtctl_in(&project, &["attach"]).code(0);

    // A terminal that waits for whole lines would cut it.
    let long = "k7m2".repeat(1_250);
    // Everything is taken back up to `long`, and then one letter of two bytes.
    let typed = format!("wrong\u{15}wrong-too\u{17}{long}ü\u{7f}\r");
    let mut terminal = Terminal::run(&sandbox, &project, "vault set STRIPE_KEY");
    terminal.answer("STRIPE_KEY", &typed);
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    assert_eq!(
        screen,
        "value for STRIPE_KEY: \r\nstored for project w8n3r6ty: STRIPE_KEY\r\n"
    );
    assert_eq!(sandbox.stripe_key(&project).unwrap(), long);

    let mut terminal = Terminal::run(&sandbox, &project, "vault set STRIPE_KEY");
    terminal.answer("STRIPE_KEY", "sk_test_1\u{3}");
    let (status, screen) = terminal.ended();
    assert_eq!(status.signal(), Some(2), "{screen}");
    assert_eq!(screen, "value for STRIPE_KEY: \r\n");
    assert_eq!(sandbox.stripe_key(&project).unwrap(), long);

    // Nothing, an arrow key, and a pasted text of several lines.
    for (typed, reason) in [
        ("\r", "it is empty"),
        ("sk_test_1\u{1b}[D\r", "it holds a control character"),
        ("-----BEGIN KEY-----\rabc\r", "it has several lines"),
    ] {
        let mut terminal = Terminal::run(&sandbox, &project, "vault set STRIPE_KEY");
        terminal.answer("STRIPE_KEY", typed);
        let (status, screen) = terminal.ended();
        assert_eq!(status.code(), Some(1));
        let error = format!(
            "error[vault_value_invalid]: the value for STRIPE_KEY was not stored: {reason}"
        );
        assert!(screen.contains(&error), "{screen}");
        assert_eq!(sandbox.stripe_key(&project).unwrap(), long);
    }
}

#[test]
fn a_signal_sets_the_terminal_back_at_any_time() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);

    let mut terminal = Terminal::run(&sandbox, &project, "vault set");
    terminal.wait_for("value for MAIL_TOKEN");
    kill_process(Pid::from_child(&terminal.child), Signal::TERM).unwrap();
    let (status, _) = terminal.ended();
    assert_eq!(status.signal(), Some(15));

    // Ctrl-C while a server that does not answer is to store the value.
    let mut terminal = Terminal::run(&sandbox, &project, "vault set");
    terminal.wait_for("value for MAIL_TOKEN");
    let server_id = Pid::from_child(&server.process);
    kill_process(server_id, Signal::STOP).unwrap();
    terminal.answer("MAIL_TOKEN", "one\r");
    terminal.wait_for("skip it: \r\n");
    terminal.person.write_all(b"\x03").unwrap();
    let (status, screen) = terminal.ended();
    kill_process(server_id, Signal::CONT).unwrap();
    assert_eq!(status.signal(), Some(2), "{screen}");
}

#[test]
fn everything_that_is_missing_is_asked_for() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.project("app", TWO_APPS);
    let stored = || {
        let listed = sandbox.data(&project, &["vault", "list"]);
        let states = listed["values"].as_array().unwrap().iter();
        states
            .map(|value| value["state"] == "stored")
            .collect::<Vec<_>>()
    };

    let mut terminal = Terminal::run(&sandbox, &project, "vault set");
    terminal.answer("MAIL_TOKEN", "\r");
    terminal.answer("STRIPE_KEY", "\u{3}");
    let (status, _) = terminal.ended();
    assert_eq!(status.signal(), Some(2));
    assert_eq!(stored(), [false, false]);

    // What was given before the command is interrupted stays.
    let mut terminal = Terminal::run(&sandbox, &project, "vault set");
    terminal.answer("MAIL_TOKEN", "one\r");
    terminal.answer("STRIPE_KEY", "\u{3}");
    let (status, _) = terminal.ended();
    assert_eq!(status.signal(), Some(2));
    assert_eq!(stored(), [true, false]);

    let mut terminal = Terminal::run(&sandbox, &project, "vault set");
    terminal.answer("STRIPE_KEY", "\r");
    let (status, screen) = terminal.ended();
    assert!(status.success());
    assert!(
        screen.ends_with("stored nothing; still missing: STRIPE_KEY\r\n"),
        "{screen}"
    );

    let mut terminal = Terminal::run(&sandbox, &project, "vault set --json");
    terminal.answer("STRIPE_KEY", "two\r");
    let (status, screen) = terminal.ended();
    assert!(status.success());
    let document = r#"{"schema_version":1,"data":{"project":"w8n3r6ty","stored":["STRIPE_KEY"]}}"#;
    assert!(screen.ends_with(&format!("{document}\r\n")), "{screen}");
    assert_eq!(stored(), [true, true]);
}
