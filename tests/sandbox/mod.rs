//! What the tests of commands share: directories, repositories and a server of
//! a test's own.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Stdio};

use snapbox::assert::DEFAULT_ACTION_ENV;
use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use snapbox::{Assert, Redactions};
use tempfile::TempDir;

/// Directories of a test's own, so that it never meets the server, the
/// repositories or the settings of the person who runs it.
pub(crate) struct Sandbox {
    _dir: TempDir,
    /// Git prints paths without links, and the folder for temporary files is
    /// behind one on macOS.
    pub(crate) path: PathBuf,
    pub(crate) runtime: PathBuf,
}

impl Sandbox {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        let runtime = path.join("run");
        let sandbox = Self {
            _dir: dir,
            path,
            runtime,
        };

        let git = std::env::var_os("PATH")
            .iter()
            .flat_map(std::env::split_paths)
            .map(|folder| folder.join("git"))
            .find(|program| program.is_file());
        fs::create_dir(sandbox.bin()).unwrap();
        symlink(git.expect("git is installed"), sandbox.bin().join("git")).unwrap();
        sandbox
    }

    pub(crate) fn bin(&self) -> PathBuf {
        self.path.join("bin")
    }

    pub(crate) fn env(&self) -> [(&'static str, PathBuf); 5] {
        [
            // Without the system's programs, no test can reach the service
            // manager of the person who runs it.
            ("PATH", self.bin()),
            ("HOME", self.path.join("home")),
            ("XDG_CONFIG_HOME", self.path.join("config")),
            ("XDG_STATE_HOME", self.path.join("state")),
            ("XDG_RUNTIME_DIR", self.runtime.clone()),
        ]
    }

    pub(crate) fn socket(&self) -> PathBuf {
        self.runtime.join("wtctl/server.sock")
    }

    pub(crate) fn log(&self) -> PathBuf {
        self.path.join("state/wtctl/server.log")
    }

    pub(crate) fn database(&self) -> PathBuf {
        self.path.join("state/wtctl/wtctl.db")
    }

    pub(crate) fn key(&self) -> PathBuf {
        self.path.join("state/wtctl/vault.key")
    }

    /// Creates a repository without commits, whose current branch is `branch`.
    pub(crate) fn repository(&self, name: &str, branch: &str) -> PathBuf {
        self.git(&self.path, &["init", "--quiet", "-b", branch, name]);
        self.path.join(name)
    }

    pub(crate) fn commit(&self, repository: &Path) {
        self.git(repository, &["add", "--all"]);
        self.git(
            repository,
            &["commit", "--quiet", "--allow-empty", "--message", "test"],
        );
    }

    /// Runs git, and returns what it printed.
    pub(crate) fn git(&self, directory: &Path, args: &[&str]) -> String {
        let output = self
            .isolated("git")
            .envs(["GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME"].map(|name| (name, "Test")))
            .envs(["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"].map(|name| (name, "test@localhost")))
            .current_dir(directory)
            .args(args)
            .assert()
            .success();
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    }

    /// Runs wtctl to its end.
    pub(crate) fn wtctl(&self, args: &[&str]) -> OutputAssert {
        self.wtctl_with(args, &[])
    }

    pub(crate) fn wtctl_with(&self, args: &[&str], env: &[(&str, &Path)]) -> OutputAssert {
        self.command(cargo_bin!("wtctl"))
            .envs(env.iter().copied())
            .args(args)
            .assert()
    }

    pub(crate) fn wtctl_in(&self, directory: &Path, args: &[&str]) -> OutputAssert {
        self.command(cargo_bin!("wtctl"))
            .current_dir(directory)
            .args(args)
            .assert()
    }

    /// A program whose output can be compared with a snapshot. There, `[SOCKET]`
    /// stands for the path of the socket, `[LOG]` for that of the log file,
    /// `[DATABASE]` for that of the database, `[KEY]` for that of the key of the
    /// vault, `[DIR]` for that of the sandbox, and `[VERSION]` for the package's
    /// version.
    pub(crate) fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut redactions = Redactions::new();
        redactions.insert("[SOCKET]", self.socket()).unwrap();
        redactions.insert("[LOG]", self.log()).unwrap();
        redactions.insert("[DATABASE]", self.database()).unwrap();
        redactions.insert("[KEY]", self.key()).unwrap();
        redactions.insert("[DIR]", self.path.clone()).unwrap();
        redactions
            .insert("[VERSION]", env!("CARGO_PKG_VERSION"))
            .unwrap();

        self.isolated(program).with_assert(
            Assert::new()
                .action_env(DEFAULT_ACTION_ENV)
                .redact_with(redactions),
        )
    }

    fn isolated(&self, program: impl AsRef<OsStr>) -> Command {
        Command::new(program)
            .envs(self.env())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
    }

    /// Runs a server, and returns once it listens.
    pub(crate) fn serve(&self, args: &[&str]) -> Server {
        let mut server = self.spawn(args);
        let mut log = String::new();
        // A server that finds no key for its vault says first that it made one.
        while !log.contains(" listening on ") {
            assert_ne!(server.log.read_line(&mut log).unwrap(), 0, "{log}");
        }
        server
    }

    /// Runs a server, and does not wait for it.
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    pub(crate) fn spawn(&self, args: &[&str]) -> Server {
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
    pub(crate) fn exchange(&self, line: &str) -> String {
        let mut stream = UnixStream::connect(self.socket()).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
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

/// Writes a program. If this process did it, a test that starts a program at that moment could
/// keep the file open, and it could not be run.
pub(crate) fn write_program(path: &Path, script: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod +x \"$1\"", "sh"])
        .arg(path)
        .stdin(format!("#!/bin/sh\n{script}\n"))
        .assert()
        .success();
}

/// Uses a port, as another program would, so that it is not given again. The server of
/// another test may have given it to something that uses it already, which does as well.
pub(crate) fn listen(port: u16) -> Option<TcpListener> {
    match TcpListener::bind(("127.0.0.1", port)) {
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => None,
        listener => Some(listener.unwrap()),
    }
}

/// A server that does not outlive its test.
pub(crate) struct Server {
    pub(crate) process: Child,
    // The server's log has a reader for as long as the server runs.
    pub(crate) log: BufReader<ChildStderr>,
}

impl Server {
    /// Waits for the server to exit with status 0, and returns what it printed.
    pub(crate) fn exited(self) -> String {
        self.exited_with(0)
    }

    pub(crate) fn exited_with(mut self, status: i32) -> String {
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
