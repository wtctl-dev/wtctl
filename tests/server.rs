//! The server as a process: running, starting, inspecting and stopping it, who
//! may use its socket, how it treats a caller of another version, and what
//! auto-start does without a service manager.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Stdio};
use std::thread;
use std::time::Duration;

use rusqlite::Connection;
use rustix::process::{Pid, Signal, kill_process};
use snapbox::assert::DEFAULT_ACTION_ENV;
use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use snapbox::{Assert, Redactions, str};
use tempfile::TempDir;

/// Directories of a test's own, so that it never meets the server of the
/// person who runs it.
struct Sandbox {
    dir: TempDir,
    runtime: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let runtime = dir.path().join("run");
        Self { dir, runtime }
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    fn env(&self) -> [(&'static str, PathBuf); 4] {
        [
            // Without the system's programs, no test can reach the service
            // manager of the person who runs it.
            ("PATH", self.bin()),
            ("HOME", self.dir.path().join("home")),
            ("XDG_STATE_HOME", self.dir.path().join("state")),
            ("XDG_RUNTIME_DIR", self.runtime.clone()),
        ]
    }

    fn socket(&self) -> PathBuf {
        self.runtime.join("wtctl/server.sock")
    }

    fn log(&self) -> PathBuf {
        self.dir.path().join("state/wtctl/server.log")
    }

    fn database(&self) -> PathBuf {
        self.dir.path().join("state/wtctl/wtctl.db")
    }

    /// The file that says that auto-start is on.
    fn registration(&self) -> PathBuf {
        self.dir.path().join(if cfg!(target_os = "macos") {
            "home/Library/LaunchAgents/dev.wtctl.server.plist"
        } else {
            "home/.config/systemd/user/wtctl.service"
        })
    }

    /// Puts programs in place of those of the service manager. They fail when
    /// `script` does.
    fn service_manager(&self, script: &str) {
        let script = format!("#!/bin/sh\n{script}\n");
        for name in ["systemctl", "launchctl"] {
            let program = self.bin().join(name);
            // If this process wrote the file, a test that starts a program at
            // that moment could keep it open, and it could not be run.
            Command::new("sh")
                .args([
                    "-c",
                    "mkdir -p \"$1\" && cat > \"$2\" && chmod +x \"$2\"",
                    "sh",
                ])
                .arg(self.bin())
                .arg(&program)
                .stdin(script.as_str())
                .assert()
                .success();
        }
    }

    fn register(&self, text: &str) {
        fs::create_dir_all(self.registration().parent().unwrap()).unwrap();
        fs::write(self.registration(), text).unwrap();
    }

    /// Registers a server that uses the directories of this sandbox.
    fn register_own(&self) {
        let (state, runtime) = (self.dir.path().join("state"), &self.runtime);
        let (state, runtime) = (state.display(), runtime.display());
        self.register(&if cfg!(target_os = "macos") {
            format!(
                "\t\t<key>XDG_STATE_HOME</key>\n\t\t<string>{state}</string>\n\
                 \t\t<key>XDG_RUNTIME_DIR</key>\n\t\t<string>{runtime}</string>\n"
            )
        } else {
            format!(
                "Environment=\"XDG_STATE_HOME={state}\"\n\
                 Environment=\"XDG_RUNTIME_DIR={runtime}\"\n"
            )
        });
    }

    /// Runs wtctl to its end. `[SOCKET]` in a snapshot stands for the path of
    /// the socket, `[LOG]` for that of the log file, `[DATABASE]` for that of
    /// the database, and `[VERSION]` for the package's version.
    fn wtctl(&self, args: &[&str]) -> OutputAssert {
        self.wtctl_with(args, &[])
    }

    fn wtctl_with(&self, args: &[&str], env: &[(&str, &Path)]) -> OutputAssert {
        let mut redactions = Redactions::new();
        redactions.insert("[SOCKET]", self.socket()).unwrap();
        redactions.insert("[LOG]", self.log()).unwrap();
        redactions.insert("[DATABASE]", self.database()).unwrap();
        redactions
            .insert("[VERSION]", env!("CARGO_PKG_VERSION"))
            .unwrap();

        Command::new(cargo_bin!("wtctl"))
            .with_assert(
                Assert::new()
                    .action_env(DEFAULT_ACTION_ENV)
                    .redact_with(redactions),
            )
            .envs(self.env())
            .envs(env.iter().copied())
            .args(args)
            .assert()
    }

    /// Runs a server, and returns once it listens.
    fn serve(&self, args: &[&str]) -> Server {
        let mut server = self.spawn(args);
        let mut line = String::new();
        server.log.read_line(&mut line).unwrap();
        assert!(line.contains(" listening on "), "{line}");
        server
    }

    /// Runs a server, and does not wait for it.
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn spawn(&self, args: &[&str]) -> Server {
        let mut process = std::process::Command::new(cargo_bin!("wtctl"))
            .arg("server")
            .args(args)
            .envs(self.env())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let log = BufReader::new(process.stderr.take().unwrap());
        Server { process, log }
    }

    /// Sends one line to the server, and returns all it answers.
    fn exchange(&self, line: &str) -> String {
        let mut stream = UnixStream::connect(self.socket()).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    /// Takes the place of the server for one connection, and gives `answer` to
    /// whatever is asked.
    fn answer_once(&self, answer: &'static str) -> thread::JoinHandle<()> {
        fs::create_dir_all(self.socket().parent().unwrap()).unwrap();
        let listener = UnixListener::bind(self.socket()).unwrap();
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut stream = BufReader::new(stream);
            stream.read_line(&mut String::new()).unwrap();
            stream.get_mut().write_all(answer.as_bytes()).unwrap();
        })
    }
}

impl Drop for Sandbox {
    /// Stops a server that `wtctl server start` has left running.
    fn drop(&mut self) {
        let _ = Command::new(cargo_bin!("wtctl"))
            .envs(self.env())
            .args(["server", "stop"])
            .output();
    }
}

/// A server that does not outlive its test.
struct Server {
    process: Child,
    // The server's log has a reader for as long as the server runs.
    log: BufReader<ChildStderr>,
}

impl Server {
    /// Waits for the server to exit with status 0, and returns what it printed.
    fn exited(self) -> String {
        self.exited_with(0)
    }

    fn exited_with(mut self, status: i32) -> String {
        let mut printed = String::new();
        let stdout = self.process.stdout.as_mut().unwrap();
        stdout.read_to_string(&mut printed).unwrap();
        assert_eq!(self.process.wait().unwrap().code(), Some(status));
        printed
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "no async runtime runs in these tests"
)]
fn pause(milliseconds: u64) {
    thread::sleep(Duration::from_millis(milliseconds));
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn status_and_stop_without_a_server() {
    let sandbox = Sandbox::new();

    sandbox
        .wtctl(&["server", "status"])
        .code(0)
        .stdout_eq(str![[r#"
no server is running at [SOCKET]
auto-start is off

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]","auto_start":false}}

"#]]);
    sandbox
        .wtctl(&["server", "stop"])
        .code(0)
        .stdout_eq(str![[r#"
no server was running

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl(&["server", "stop", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"stopped":false}}

"#]]);

    assert!(!sandbox.socket().exists());
    assert!(!sandbox.database().exists());
}

#[test]
fn status_and_stop_with_a_server() {
    let sandbox = Sandbox::new();

    let server = sandbox.serve(&[]);
    sandbox
        .wtctl(&["server", "status"])
        .code(0)
        .stdout_eq(str![[r#"
server [VERSION] is running at [SOCKET]
its database is [DATABASE], with layout version 1
auto-start is off

"#]]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
    sandbox
        .wtctl(&["server", "stop"])
        .code(0)
        .stdout_eq(str![[r#"
the server has stopped

"#]]);
    assert!(!sandbox.socket().exists());
    assert_eq!(server.exited(), "");

    let server = sandbox.serve(&["--json"]);
    sandbox
        .wtctl(&["server", "stop", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"stopped":true}}

"#]]);
    assert!(!sandbox.socket().exists());
    assert_eq!(server.exited(), "{\"schema_version\":1,\"data\":{}}\n");
}

#[test]
fn a_second_server_is_kept_out() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);

    sandbox
        .wtctl(&["server"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[server_already_running]: a server is already running for this user

"#]]);

    // Each of the two directories is enough to find the first server.
    for variable in ["XDG_RUNTIME_DIR", "XDG_STATE_HOME"] {
        let other = sandbox.dir.path().join("other");
        sandbox
            .wtctl_with(&["server", "--json"], &[(variable, &other)])
            .code(1)
            .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"server_already_running","message":"a server is already running for this user"}}

"#]]);
    }

    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
}

#[test]
fn only_the_owner_can_reach_the_socket() {
    let sandbox = Sandbox::new();
    // A directory that is already there, and open to everyone, is closed.
    let directory = sandbox.runtime.join("wtctl");
    fs::create_dir_all(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();

    let _server = sandbox.serve(&[]);

    assert_eq!(mode(&directory), 0o700);
    assert_eq!(mode(&sandbox.dir.path().join("state/wtctl")), 0o700);
    assert_eq!(mode(&sandbox.socket()), 0o600);
    assert_eq!(mode(&sandbox.database()), 0o600);
}

#[test]
fn a_database_that_cannot_be_used() {
    let sandbox = Sandbox::new();
    fs::create_dir_all(sandbox.database().parent().unwrap()).unwrap();
    fs::write(sandbox.database(), "not a database").unwrap();

    sandbox
        .wtctl(&["server"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[server_start_failed]: cannot use the database [DATABASE]: file is not a database

"#]]);
    assert_eq!(
        fs::read_to_string(sandbox.database()).unwrap(),
        "not a database"
    );
    assert!(!sandbox.socket().exists());
}

/// A command that concluded that no server is there would be wrong a moment
/// later.
#[test]
fn commands_wait_for_a_server_that_opens_its_database() {
    for (command, answer) in [
        ("start", "{\"started\":false}"),
        ("stop", "{\"stopped\":true}"),
    ] {
        let sandbox = Sandbox::new();
        drop(sandbox.serve(&[]));
        let database = Connection::open(sandbox.database()).unwrap();
        database.execute_batch("BEGIN EXCLUSIVE").unwrap();

        let _server = sandbox.spawn(&[]);
        let is_found = (0..100).any(|_| {
            pause(20);
            UnixStream::connect(sandbox.socket()).is_ok()
        });
        assert!(is_found, "the server cannot be found");
        let release = thread::spawn(move || {
            pause(1500);
            drop(database);
        });

        let output = sandbox.wtctl(&["server", command, "--json"]).code(0);
        let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
        assert!(printed.contains(answer), "{printed}");
        release.join().unwrap();
    }
}

#[test]
fn a_database_of_a_newer_wtctl_is_refused() {
    let sandbox = Sandbox::new();
    drop(sandbox.serve(&[]));
    // SQLite keeps the layout version in these bytes of the file.
    let mut content = fs::read(sandbox.database()).unwrap();
    content[60..64].copy_from_slice(&9_u32.to_be_bytes());
    fs::write(sandbox.database(), &content).unwrap();

    sandbox
        .wtctl(&["server", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"database_too_new","message":"cannot use the database [DATABASE]: a newer wtctl has changed its layout to version 9, and this one knows no version above 1"}}

"#]]);
    assert_eq!(fs::read(sandbox.database()).unwrap(), content);
}

#[test]
fn a_server_that_cannot_create_its_directory() {
    let mut sandbox = Sandbox::new();
    let file = sandbox.dir.path().join("file");
    fs::write(&file, "").unwrap();
    sandbox.runtime = file;

    let output = sandbox.wtctl(&["server", "--json"]).code(1);
    let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(printed.contains("\"code\":\"server_start_failed\""));
    assert!(printed.contains(&format!("cannot create {}", sandbox.runtime.display())));

    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]","auto_start":false}}

"#]]);
}

#[test]
fn a_socket_left_by_a_dead_server_is_replaced() {
    let sandbox = Sandbox::new();
    // Dropping a server kills it outright.
    drop(sandbox.serve(&[]));
    assert!(sandbox.socket().exists());

    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]","auto_start":false}}

"#]]);

    let _server = sandbox.serve(&[]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
}

#[test]
fn a_signal_stops_the_server() {
    for signal in [Signal::INT, Signal::TERM] {
        let sandbox = Sandbox::new();
        let server = sandbox.serve(&[]);

        kill_process(Pid::from_child(&server.process), signal).unwrap();

        server.exited();
        assert!(!sandbox.socket().exists());
    }
}

#[test]
fn a_request_from_another_version_is_refused() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);

    // The request is one this version does not know, as a newer CLI may send.
    let answer = sandbox.exchange("{\"version\":\"0.0.0\",\"request\":\"unheard_of\"}\n");

    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        answer,
        format!("{{\"version\":\"{version}\",\"error\":{{\"kind\":\"version_mismatch\"}}}}\n")
    );
}

#[test]
fn another_version_can_stop_the_server() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);

    let answer = sandbox.exchange("{\"version\":\"0.0.0\",\"request\":\"stop\"}\n");

    // The end of the answer means that the server is gone.
    assert!(!sandbox.socket().exists());
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        answer,
        format!("{{\"version\":\"{version}\",\"ok\":{{}}}}\n")
    );
    server.exited();
}

#[test]
fn a_stop_is_noticed_after_another_request_has_ended() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);

    let mut stop = UnixStream::connect(sandbox.socket()).unwrap();
    stop.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    sandbox.wtctl(&["server", "status"]).code(0);
    stop.write_all(b"{\"version\":\"0.0.0\",\"request\":\"stop\"}\n")
        .unwrap();

    stop.read_to_end(&mut Vec::new()).unwrap();
    server.exited();
}

#[test]
fn a_server_that_is_stopping_still_answers() {
    let sandbox = Sandbox::new();
    let server = sandbox.serve(&[]);
    let ask_to_stop = || {
        let mut stream = BufReader::new(UnixStream::connect(sandbox.socket()).unwrap());
        let request = b"{\"version\":\"0.0.0\",\"request\":\"stop\"}\n";
        stream.get_mut().write_all(request).unwrap();
        let mut answer = String::new();
        stream.read_line(&mut answer).unwrap();
        assert!(answer.contains("\"ok\""), "{answer}");
        stream
    };

    // A caller that sends nothing holds up the exit.
    let idle = UnixStream::connect(sandbox.socket()).unwrap();
    let first = ask_to_stop();
    let second = ask_to_stop();
    sandbox.wtctl(&["server", "status"]).code(0);

    drop(idle);
    for mut stop in [first, second] {
        assert_eq!(stop.read_to_end(&mut Vec::new()).unwrap(), 0);
    }
    server.exited();
    assert!(!sandbox.socket().exists());
}

#[test]
fn no_server_can_run_where_a_socket_path_is_too_long() {
    let mut sandbox = Sandbox::new();
    sandbox.runtime = sandbox.dir.path().join("x".repeat(120));

    let output = sandbox.wtctl(&["server", "--json"]).code(1);
    let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(printed.contains("\"code\":\"server_start_failed\""));
    assert!(printed.contains("point XDG_RUNTIME_DIR at a shorter path"));

    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]","auto_start":false}}

"#]]);
    sandbox
        .wtctl(&["server", "stop", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"stopped":false}}

"#]]);
}

#[test]
fn status_reports_a_server_of_another_version() {
    let sandbox = Sandbox::new();
    let server =
        sandbox.answer_once("{\"version\":\"0.0.0\",\"error\":{\"kind\":\"version_mismatch\"}}\n");

    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"0.0.0","auto_start":false}}

"#]]);
    server.join().unwrap();
}

#[test]
fn a_connection_closed_without_an_answer() {
    let sandbox = Sandbox::new();
    let server = sandbox.answer_once("");

    sandbox
        .wtctl(&["server", "status"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[server_unreachable]: cannot reach the server at [SOCKET]: the connection was closed before a whole message arrived

"#]]);
    server.join().unwrap();
}

#[test]
fn start_gives_a_detached_server() {
    let sandbox = Sandbox::new();

    sandbox
        .wtctl(&["server", "start", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"started":true}}

"#]]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
    let log = fs::read_to_string(sandbox.log()).unwrap();
    assert!(log.contains("Z  INFO listening on "), "{log}");
    assert_eq!(mode(&sandbox.log()), 0o600);

    sandbox
        .wtctl(&["server", "start", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"started":false}}

"#]]);
    sandbox
        .wtctl(&["server", "start"])
        .code(0)
        .stdout_eq(str![[r#"
a server is already running

"#]]);
    // Nothing was started, not even a server that found the first one's lock.
    assert_eq!(fs::read_to_string(sandbox.log()).unwrap(), log);

    sandbox
        .wtctl(&["server", "stop", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"stopped":true}}

"#]]);
    assert!(!sandbox.socket().exists());

    sandbox
        .wtctl(&["server", "start"])
        .code(0)
        .stdout_eq(str![[r#"
the server has started

"#]])
        .stderr_eq(str![""]);
}

#[test]
fn restart_with_and_without_a_server() {
    let sandbox = Sandbox::new();

    sandbox
        .wtctl(&["server", "restart", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"stopped":false,"started":true}}

"#]]);
    sandbox
        .wtctl(&["server", "restart", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"stopped":true,"started":true}}

"#]]);
    sandbox
        .wtctl(&["server", "restart"])
        .code(0)
        .stdout_eq(str![[r#"
the server has stopped
the server has started

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
}

#[test]
fn start_leaves_a_server_of_another_version_alone() {
    let sandbox = Sandbox::new();
    let server =
        sandbox.answer_once("{\"version\":\"0.0.0\",\"error\":{\"kind\":\"version_mismatch\"}}\n");

    sandbox
        .wtctl(&["server", "start"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[version_mismatch]: this is wtctl [VERSION], but the running server is version 0.0.0; run `wtctl server restart` to replace it

"#]]);
    server.join().unwrap();
    assert!(!sandbox.log().exists());
}

#[test]
fn a_detached_server_that_cannot_start() {
    let mut sandbox = Sandbox::new();
    let file = sandbox.dir.path().join("file");
    fs::write(&file, "").unwrap();
    sandbox.runtime = file;

    sandbox
        .wtctl(&["server", "start", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"server_start_failed","message":"the server did not start: it exited before it answered; its log is [LOG]"}}

"#]]);

    let log = fs::read_to_string(sandbox.log()).unwrap();
    let reason = format!(
        "error[server_start_failed]: cannot create {}",
        sandbox.runtime.display()
    );
    assert!(log.starts_with(&reason), "{log}");
}

#[test]
fn a_server_that_lost_its_socket_exits() {
    let removed = Sandbox::new();
    let replaced = Sandbox::new();
    let servers = [removed.serve(&[]), replaced.serve(&[])];

    fs::remove_file(removed.socket()).unwrap();
    fs::remove_file(replaced.socket()).unwrap();
    fs::write(replaced.socket(), "something else").unwrap();

    // A failure, so that a service manager starts the server again.
    for server in servers {
        server.exited_with(1);
    }
    assert_eq!(
        fs::read_to_string(replaced.socket()).unwrap(),
        "something else"
    );
    removed
        .wtctl(&["server", "start", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"started":true}}

"#]]);
}

#[test]
fn start_waits_for_a_stopping_server_to_exit() {
    let sandbox = Sandbox::new();
    let mut server = sandbox.serve(&[]);
    // A caller that sends nothing holds up the exit for a few seconds.
    let _idle = UnixStream::connect(sandbox.socket()).unwrap();
    kill_process(Pid::from_child(&server.process), Signal::TERM).unwrap();
    let mut line = String::new();
    server.log.read_line(&mut line).unwrap();
    assert!(line.contains(" stopping: "), "{line}");

    sandbox
        .wtctl(&["server", "start", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"started":true}}

"#]]);

    server.exited();
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
}

#[test]
fn auto_start_is_off_until_it_is_turned_on() {
    let sandbox = Sandbox::new();

    sandbox
        .wtctl(&["server", "auto-start"])
        .code(0)
        .stdout_eq(str![[r#"
auto-start is off

"#]]);
    // Turning it off needs no service manager when there is nothing to remove.
    for args in [
        ["server", "auto-start", "--json"].as_slice(),
        &["server", "auto-start", "off", "--json"],
    ] {
        sandbox.wtctl(args).code(0).stdout_eq(str![[r#"
{"schema_version":1,"data":{"auto_start":false}}

"#]]);
    }
}

#[test]
fn auto_start_needs_a_service_manager() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);

    let output = sandbox.wtctl(&["server", "auto-start", "on", "--json"]);
    let printed = String::from_utf8(output.code(1).get_output().stdout.clone()).unwrap();
    assert!(
        printed.contains("\"code\":\"auto_start_unavailable\""),
        "{printed}"
    );
    assert!(printed.contains("run `wtctl server start`"), "{printed}");

    assert!(!sandbox.registration().exists());
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);
}

/// A server outside the service manager would not come back after a crash.
#[test]
fn no_server_is_started_outside_the_service_manager() {
    let sandbox = Sandbox::new();
    sandbox.register("");
    let fails = |args: &[&str]| {
        let output = sandbox.wtctl(args).code(1);
        let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
        assert!(
            printed.contains("\"code\":\"auto_start_unavailable\""),
            "{printed}"
        );
    };

    fails(&["server", "start", "--json"]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]","auto_start":true}}

"#]]);

    // A server that is running is not stopped when none could follow it.
    let _server = sandbox.serve(&[]);
    fails(&["server", "restart", "--json"]);
    fails(&["server", "auto-start", "off", "--json"]);
    sandbox
        .wtctl(&["server", "status"])
        .code(0)
        .stdout_eq(str![[r#"
server [VERSION] is running at [SOCKET]
its database is [DATABASE], with layout version 1
auto-start is on

"#]]);
}

#[test]
fn auto_start_that_is_refused_changes_nothing() {
    let sandbox = Sandbox::new();
    sandbox.service_manager(
        r#"case "$*" in *enable*|*bootstrap*) echo "not today" >&2; exit 1;; esac"#,
    );
    sandbox.wtctl(&["server", "start"]).code(0);

    let refused = || {
        sandbox
            .wtctl(&["server", "auto-start", "on"])
            .code(1)
            .get_output()
            .stderr
            .clone()
    };
    let printed = String::from_utf8(refused()).unwrap();
    assert!(
        printed.starts_with("error[auto_start_failed]: "),
        "{printed}"
    );
    assert!(printed.contains("not today"), "{printed}");
    assert!(!sandbox.registration().exists());
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":false}}

"#]]);

    // A registration that was there before is put back. It does not work either,
    // but the server that was running is not lost with it.
    sandbox.register("from before");
    refused();
    let output = sandbox.wtctl(&["server", "status"]).code(0);
    let printed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(printed.contains(" is running at "), "{printed}");
    assert_eq!(
        fs::read_to_string(sandbox.registration()).unwrap(),
        "from before"
    );
}

#[test]
fn a_registration_of_another_program_is_not_started() {
    let sandbox = Sandbox::new();
    sandbox.service_manager("exit 0");
    sandbox.register("of another program");
    let _server = sandbox.serve(&[]);

    let output = sandbox.wtctl(&["server", "restart"]).code(1);
    let printed = String::from_utf8(output.get_output().stderr.clone()).unwrap();
    assert!(
        printed.starts_with("error[auto_start_failed]: "),
        "{printed}"
    );
    assert!(
        printed.contains("run `wtctl server auto-start on`"),
        "{printed}"
    );

    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]","database":"[DATABASE]","database_layout":1,"auto_start":true}}

"#]]);
}

#[test]
fn stop_leaves_the_service_of_other_directories_alone() {
    let sandbox = Sandbox::new();
    let calls = sandbox.dir.path().join("calls");
    sandbox.service_manager(&format!("echo \"$*\" >> '{}'", calls.display()));
    sandbox.register_own();
    let stops = || {
        let calls = fs::read_to_string(&calls).unwrap_or_default();
        calls.contains("stop") || calls.contains("bootout")
    };

    let other = sandbox.dir.path().join("other");
    let others = [
        ("XDG_STATE_HOME", other.as_path()),
        ("XDG_RUNTIME_DIR", &other),
    ];
    sandbox.wtctl_with(&["server", "stop"], &others).code(0);
    assert!(!stops());

    // Its own may be about to start again after a crash.
    sandbox.wtctl(&["server", "stop"]).code(0);
    assert!(stops());
}

#[test]
fn turning_auto_start_off_from_another_shell_keeps_the_server() {
    // With the first alone, the two shells still share a socket.
    for differing in [
        ["XDG_STATE_HOME"].as_slice(),
        &["XDG_STATE_HOME", "XDG_RUNTIME_DIR"],
    ] {
        let sandbox = Sandbox::new();
        let [_, _, (_, state), (_, runtime)] = sandbox.env();
        // The service manager stops its server when the registration goes.
        sandbox.service_manager(&format!(
            r#"case "$*" in *disable*|*bootout*)
                XDG_STATE_HOME='{}' XDG_RUNTIME_DIR='{}' '{}' server stop;; esac"#,
            state.display(),
            runtime.display(),
            cargo_bin!("wtctl").display(),
        ));
        sandbox.register_own();
        let server = sandbox.serve(&[]);

        let other = sandbox.dir.path().join("other");
        let others: Vec<_> = differing
            .iter()
            .map(|name| (*name, other.as_path()))
            .collect();
        sandbox
            .wtctl_with(&["server", "auto-start", "off"], &others)
            .code(0);

        server.exited();
        sandbox
            .wtctl(&["server", "status"])
            .code(0)
            .stdout_eq(str![[r#"
server [VERSION] is running at [SOCKET]
its database is [DATABASE], with layout version 1
auto-start is off

"#]]);
    }
}

/// Otherwise `start` could put a server in the way of the one that the service
/// manager is about to start.
#[test]
fn start_waits_until_auto_start_is_turned_on_or_has_failed() {
    let sandbox = Sandbox::new();
    let (entered, go) = (
        sandbox.dir.path().join("entered"),
        sandbox.dir.path().join("go"),
    );
    sandbox.service_manager(&format!(
        r#"case "$*" in *enable*|*bootstrap*)
            : > '{}'; while [ ! -e '{}' ]; do /bin/sleep 0.05; done; exit 1;; esac"#,
        entered.display(),
        go.display(),
    ));

    thread::scope(|scope| {
        let on = scope.spawn(|| sandbox.wtctl(&["server", "auto-start", "on"]).code(1));
        while !entered.exists() {
            assert!(!on.is_finished(), "nothing was registered");
            pause(20);
        }
        // Auto-start is one for all shells, whatever directories they use.
        let other = sandbox.dir.path().join("other");
        let sandbox = &sandbox;
        let start = scope.spawn(move || {
            let others = [("XDG_STATE_HOME", other.as_path())];
            let output = sandbox.wtctl_with(&["server", "start", "--json"], &others);
            String::from_utf8(output.get_output().stdout.clone()).unwrap()
        });
        pause(500);
        let has_waited = !start.is_finished();
        fs::write(&go, "").unwrap();

        let printed = start.join().unwrap();
        assert!(has_waited, "{printed}");
        assert!(printed.contains("{\"started\":true}"), "{printed}");
    });
}
