//! wtctl in a terminal, for the tests of commands that ask for something.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use rustix::fs::{Mode, OFlags};
use rustix::process::{ioctl_tiocsctty, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, tcgetattr};
use snapbox::cmd::cargo_bin;

use crate::sandbox::Sandbox;

/// wtctl in a terminal, as a person would use it.
pub(crate) struct Terminal {
    /// The side of the person.
    person: File,
    /// The side of the program. It stays open, so that the settings can be looked at
    /// after the program has ended.
    program: OwnedFd,
    pub(crate) child: Child,
    output: Receiver<Vec<u8>>,
    screen: String,
}

/// Tells the test below which terminal to use.
const TERMINAL: &str = "WTCTL_TEST_TERMINAL";
const ARGUMENTS: &str = "WTCTL_TEST_ARGUMENTS";
/// Files for standard output and standard error, which are the terminal without them.
pub(crate) const STDOUT: &str = "WTCTL_TEST_STDOUT";
pub(crate) const STDERR: &str = "WTCTL_TEST_STDERR";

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
    let output = |variable| match std::env::var_os(variable) {
        Some(path) => File::create(path).unwrap(),
        None => terminal.try_clone().unwrap(),
    };
    let error = Command::new(cargo_bin!("wtctl"))
        .args(arguments.split_whitespace())
        .stdin(terminal.try_clone().unwrap())
        .stdout(output(STDOUT))
        .stderr(output(STDERR))
        .exec();
    panic!("{error}");
}

impl Terminal {
    pub(crate) fn run(sandbox: &Sandbox, project: &Path, arguments: &str) -> Self {
        Self::start(sandbox, project, arguments, None)
    }

    /// The same as `run`, with `STDOUT` or `STDERR` in a file.
    pub(crate) fn run_into(
        (output, file): (&str, &Path),
        sandbox: &Sandbox,
        project: &Path,
        arguments: &str,
    ) -> Self {
        Self::start(sandbox, project, arguments, Some((output, file)))
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn start(
        sandbox: &Sandbox,
        project: &Path,
        arguments: &str,
        file: Option<(&str, &Path)>,
    ) -> Self {
        let person = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&person).unwrap();
        unlockpt(&person).unwrap();
        let name = ptsname(&person, Vec::new()).unwrap();
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let program = rustix::fs::open(&name, flags, Mode::empty()).unwrap();
        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "terminal::become_wtctl_in_a_terminal",
            ])
            .envs(sandbox.env())
            .env(TERMINAL, name.to_str().unwrap())
            .env(ARGUMENTS, arguments)
            .envs(file)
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

    pub(crate) fn is_showing(&self) -> bool {
        // Once wtctl has ended, macOS answers this only on the side of the person.
        let modes = tcgetattr(&self.person).unwrap().local_modes;
        let set = LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG | LocalModes::IEXTEN;
        modes.contains(set)
    }

    /// Types these keys.
    pub(crate) fn press(&mut self, keys: &str) {
        self.person.write_all(keys.as_bytes()).unwrap();
    }

    /// Waits until `text` is on the screen.
    pub(crate) fn wait_for(&mut self, text: &str) {
        while !self.screen.contains(text) {
            let more = self.output.recv_timeout(Duration::from_secs(10));
            let more = more.unwrap_or_else(|_| panic!("no {text:?} in {:?}", self.screen));
            self.screen.push_str(&String::from_utf8(more).unwrap());
        }
    }

    /// Waits for wtctl to end, and returns how it did and all that was on the screen.
    pub(crate) fn ended(mut self) -> (ExitStatus, String) {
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
