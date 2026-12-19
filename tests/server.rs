//! The server as a process: running, starting, inspecting and stopping it, who
//! may use its socket, and how it treats a caller of another version.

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

    fn env(&self) -> [(&'static str, PathBuf); 3] {
        [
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

    /// Runs wtctl to its end. `[SOCKET]` in a snapshot stands for the path of
    /// the socket, `[LOG]` for that of the log file, and `[VERSION]` for the
    /// package's version.
    fn wtctl(&self, args: &[&str]) -> OutputAssert {
        self.wtctl_with(args, &[])
    }

    fn wtctl_with(&self, args: &[&str], env: &[(&str, &Path)]) -> OutputAssert {
        let mut redactions = Redactions::new();
        redactions.insert("[SOCKET]", self.socket()).unwrap();
        redactions.insert("[LOG]", self.log()).unwrap();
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
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn serve(&self, args: &[&str]) -> Server {
        let mut process = std::process::Command::new(cargo_bin!("wtctl"))
            .arg("server")
            .args(args)
            .envs(self.env())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let mut log = BufReader::new(process.stderr.take().unwrap());
        let mut line = String::new();
        log.read_line(&mut line).unwrap();
        let server = Server { process, log };
        assert!(line.contains(" listening on "), "{line}");
        server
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
    fn exited(mut self) -> String {
        let mut printed = String::new();
        let stdout = self.process.stdout.as_mut().unwrap();
        stdout.read_to_string(&mut printed).unwrap();
        assert_eq!(self.process.wait().unwrap().code(), Some(0));
        printed
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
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

"#]])
        .stderr_eq(str![""]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]"}}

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

"#]]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]"}}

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
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]"}}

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
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]"}}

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
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]"}}

"#]]);

    let _server = sandbox.serve(&[]);
    sandbox
        .wtctl(&["server", "status", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]"}}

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
{"schema_version":1,"data":{"running":false,"socket":"[SOCKET]"}}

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
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"0.0.0"}}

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
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]"}}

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
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]"}}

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

    for server in servers {
        server.exited();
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
{"schema_version":1,"data":{"running":true,"socket":"[SOCKET]","version":"[VERSION]"}}

"#]]);
}
