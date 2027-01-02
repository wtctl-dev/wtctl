//! The script that installs wtctl and upgrades it. Programs of the tests take the place of
//! `curl` and of `uname`, so nothing comes from the network.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use snapbox::str;

use sandbox::{Sandbox, write_program};

const ARCHIVE: &str = "wtctl-x86_64-unknown-linux-musl.tar.gz";

/// Where GitHub leads to from the address of the newest release.
const NEWEST: &str = concat!(
    "https://github.com/wtctl-dev/wtctl/releases/tag/v",
    env!("CARGO_PKG_VERSION")
);

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/website/public/install.sh");

/// What the script needs of the system.
const TOOLS: [&str; 13] = [
    "awk",
    "gzip",
    "ln",
    "mkdir",
    "mktemp",
    "mv",
    "readlink",
    "rm",
    "sed",
    "sha256sum",
    "shasum",
    "sleep",
    "tar",
];

impl Sandbox {
    /// A machine for the script, and a release whose wtctl is this script.
    fn with_release(wtctl: &str) -> Self {
        let sandbox = Self::new();
        let path = std::env::var_os("PATH").unwrap();
        for tool in TOOLS {
            let mut found = std::env::split_paths(&path).map(|folder| folder.join(tool));
            // A system has only one of the two that make checksums.
            if let Some(found) = found.find(|program| program.is_file()) {
                symlink(found, sandbox.bin().join(tool)).unwrap();
            }
        }
        sandbox.system("Linux", "x86_64");
        let curl = format!(
            "while [ $# -gt 1 ]; do\n\
             [ \"$1\" = --output ] && to=\"$2\"\n\
             [ \"$1\" = --write-out ] && echo '{NEWEST}' && exit\n\
             shift; done\n\
             echo \"$1\" >> '{0}/urls'; exec /bin/cp \"{0}/release/${{1##*/}}\" \"$to\"",
            sandbox.path.display()
        );
        write_program(&sandbox.bin().join("curl"), &curl);

        let release = sandbox.path.join("release");
        write_program(&release.join("wtctl"), wtctl);
        let script = format!(
            "tar -czf {ARCHIVE} wtctl\n\
             if command -v sha256sum; then sha256sum {ARCHIVE}; else shasum -a 256 {ARCHIVE}; fi |\n\
             grep {ARCHIVE} > SHA256SUMS"
        );
        let packed = Command::new("/bin/sh").args(["-c", &script]);
        packed.current_dir(&release).assert().success();
        sandbox
    }

    fn system(&self, name: &str, processor: &str) {
        let script = format!("[ \"$1\" = -s ] && echo {name} || echo {processor}");
        write_program(&self.bin().join("uname"), &script);
    }

    /// Runs the script in this way.
    fn installer(&self, shell_command: &str) -> Command {
        self.command("/bin/sh")
            .args(["-c", shell_command, SCRIPT])
            .current_dir(&self.path)
            .env("SHELL", "/bin/zsh")
            .env_remove("WTCTL_VERSION")
            .env_remove("WTCTL_INSTALL_DIR")
    }

    fn install(&self) -> OutputAssert {
        self.installer("/bin/sh \"$0\"").assert()
    }

    /// The folder that the script installs into.
    fn folder(&self) -> PathBuf {
        self.path.join("home/.local/bin")
    }
}

/// A wtctl that is the one of these tests.
fn working() -> String {
    format!("exec '{}' \"$@\"", cargo_bin!("wtctl").display())
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_first_install_says_what_is_left_to_do() {
    let sandbox = Sandbox::with_release(&working());

    sandbox
        .install()
        .code(0)
        .stderr_eq(str![""])
        .stdout_eq(str![[r#"
Downloading https://github.com/wtctl-dev/wtctl/releases/download/v[VERSION]/wtctl-x86_64-unknown-linux-musl.tar.gz
Installed wtctl [VERSION] as [DIR]/home/.local/bin/wtctl

[DIR]/home/.local/bin is not on your PATH. To add it, run this, and open a new terminal:
  echo 'export PATH="[DIR]/home/.local/bin:$PATH"' >> ~/.zshrc

Next, start the server of wtctl:
  wtctl server start           # until the machine restarts
  wtctl server auto-start on   # now, and each time you log in

"#]]);
    assert_eq!(names(&sandbox.folder()), ["wtctl"]);
    let installed = sandbox.command(sandbox.folder().join("wtctl"));
    installed.arg("--version").assert().code(0);
}

#[test]
fn an_upgrade_starts_the_server_again() {
    let sandbox = Sandbox::with_release(&working());
    let wtctl = sandbox.folder().join("wtctl");
    write_program(&wtctl, "exit 1");
    let server = sandbox.serve(&[]);

    sandbox
        .install()
        .code(0)
        .stderr_eq(str![""])
        .stdout_eq(str![[r#"
...
Installed wtctl [VERSION] as [DIR]/home/.local/bin/wtctl
the server has started
...
"#]]);
    server.exited();
    let status = sandbox.command(&wtctl).args(["server", "status"]).assert();
    status.code(0).stdout_eq(str![[r#"
server [VERSION] is running at [SOCKET]
...
"#]]);
}

/// Its terminal can be closed while the server is stopped.
#[test]
fn an_upgrade_whose_output_nobody_reads_starts_the_server_again() {
    let sandbox = Sandbox::with_release(&working());
    let server = sandbox.serve(&[]);

    let reads_one_line = sandbox.installer("/bin/sh \"$0\" | read -r _");
    reads_one_line.assert().code(0);
    server.exited();
    sandbox
        .wtctl(&["server", "start", "--json"])
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"started":false}}

"#]]);
    assert_eq!(names(&sandbox.folder()), ["wtctl"]);
}

#[test]
fn a_version_that_is_there_is_left_alone() {
    let sandbox = Sandbox::with_release(&working());
    write_program(&sandbox.folder().join("wtctl"), &working());
    let mut server = sandbox.serve(&[]);

    let installed = sandbox.install().code(0).stderr_eq(str![""]);
    installed.stdout_eq(str![[r#"
wtctl [VERSION] is installed already as [DIR]/home/.local/bin/wtctl

[DIR]/home/.local/bin is not on your PATH. To add it, run this, and open a new terminal:
  echo 'export PATH="[DIR]/home/.local/bin:$PATH"' >> ~/.zshrc

"#]]);
    assert!(!sandbox.path.join("urls").exists(), "it has downloaded");
    assert_eq!(names(&sandbox.folder()), ["wtctl"]);
    let exited = server.process.try_wait().unwrap();
    assert!(exited.is_none(), "the server has stopped: {exited:?}");

    // As after a run that was killed before it started the server again.
    sandbox.wtctl(&["server", "stop"]).code(0);
    sandbox.install().code(0).stdout_eq(str![[r#"
wtctl [VERSION] is installed already as [DIR]/home/.local/bin/wtctl
...
Next, start the server of wtctl:
...
"#]]);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "snapbox cannot run a program in the background"
)]
fn a_run_waits_for_another_one_and_looks_again() {
    let sandbox = Sandbox::with_release(&working());
    let wtctl = sandbox.folder().join("wtctl");
    write_program(&wtctl, "echo old");
    let lock = sandbox.folder().join(".wtctl-install.lock");
    // This process takes the place of the other run.
    symlink(std::process::id().to_string(), &lock).unwrap();
    let mut server = sandbox.serve(&[]);

    let mut run = std::process::Command::new("/bin/sh")
        .arg(SCRIPT)
        .env_clear()
        .envs(sandbox.env())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(run.stdout.take().unwrap()).lines();
    let mut says = |words: &str| lines.any(|line| line.unwrap().contains(words));
    assert!(says("Waiting for another run"));
    write_program(&wtctl, &working());
    fs::remove_file(&lock).unwrap();

    assert!(says(" is installed already as "));
    assert!(run.wait().unwrap().success());
    assert_eq!(names(&sandbox.folder()), ["wtctl"]);
    let exited = server.process.try_wait().unwrap();
    assert!(exited.is_none(), "the server has stopped: {exited:?}");
}

#[test]
fn a_run_that_was_killed_keeps_no_other_out() {
    let sandbox = Sandbox::with_release(&working());
    let ended = Command::new("/bin/sh").args(["-c", "echo $$"]).assert();
    let id = String::from_utf8_lossy(&ended.get_output().stdout).into_owned();
    fs::create_dir_all(sandbox.folder()).unwrap();
    // The ID can belong to another program by now. Then it takes two minutes, and here no time.
    fs::remove_file(sandbox.bin().join("sleep")).unwrap();
    write_program(&sandbox.bin().join("sleep"), "");
    for id in [id.trim(), &std::process::id().to_string()] {
        let lock = sandbox.folder().join(".wtctl-install.lock");
        symlink(id, lock).unwrap();
        write_program(&sandbox.folder().join("wtctl"), "echo old");

        sandbox.install().code(0).stdout_eq(str![[r#"
Downloading [..]
...
Installed wtctl [VERSION] as [DIR]/home/.local/bin/wtctl
...
"#]]);
        assert_eq!(names(&sandbox.folder()), ["wtctl"]);
    }
}

#[test]
fn a_version_and_a_folder_can_be_chosen() {
    let sandbox = Sandbox::with_release(&working());

    let installer = sandbox.installer("/bin/sh \"$0\"");
    let installer = installer.env("WTCTL_VERSION", env!("CARGO_PKG_VERSION"));
    let installer = installer.env("WTCTL_INSTALL_DIR", "my tools");
    installer.assert().code(0).stdout_eq(str![[r#"
Downloading https://github.com/wtctl-dev/wtctl/releases/download/v[VERSION]/wtctl-x86_64-unknown-linux-musl.tar.gz
Installed wtctl [VERSION] as [DIR]/my tools/wtctl
...
"#]]);
    assert_eq!(names(&sandbox.path.join("my tools")), ["wtctl"]);
}

#[test]
fn nothing_changes_when_the_new_wtctl_cannot_be_trusted() {
    let damaged = Sandbox::with_release(&working());
    let sums = format!("{}  {ARCHIVE}\n", "0".repeat(64));
    fs::write(damaged.path.join("release/SHA256SUMS"), sums).unwrap();
    let incomplete = Sandbox::with_release(&working());
    fs::remove_file(incomplete.path.join("release/SHA256SUMS")).unwrap();
    let broken = Sandbox::with_release("exit 1");

    for (sandbox, reason) in [
        (
            damaged,
            "the checksum of wtctl-x86_64-unknown-linux-musl.tar.gz is not that",
        ),
        (incomplete, "cannot download https://github.com/"),
        (broken, "the new wtctl does not run on this machine"),
    ] {
        let wtctl = sandbox.folder().join("wtctl");
        write_program(&wtctl, "echo old");
        let mut server = sandbox.serve(&[]);

        let failed = sandbox.install().code(1);
        let said = String::from_utf8_lossy(&failed.get_output().stderr).into_owned();
        assert!(said.contains(&format!("error: {reason}")), "{said}");
        assert!(fs::read_to_string(&wtctl).unwrap().contains("echo old"));
        assert_eq!(names(&sandbox.folder()), ["wtctl"]);
        let exited = server.process.try_wait().unwrap();
        assert!(exited.is_none(), "the server has stopped: {exited:?}");
    }
}

#[test]
fn each_system_gets_its_own_binary() {
    let sandbox = Sandbox::with_release(&working());
    for (name, processor, target) in [
        ("Linux", "aarch64", "aarch64-unknown-linux-musl"),
        ("Darwin", "x86_64", "x86_64-apple-darwin"),
        ("Darwin", "arm64", "aarch64-apple-darwin"),
    ] {
        sandbox.system(name, processor);
        // The release of this test does not have it.
        sandbox.install().code(1);
        let urls = fs::read_to_string(sandbox.path.join("urls")).unwrap();
        let last = urls.lines().last().unwrap();
        assert!(last.ends_with(&format!("/wtctl-{target}.tar.gz")), "{last}");
    }

    sandbox.system("FreeBSD", "amd64");
    sandbox.install().code(1).stdout_eq(str![""]).stderr_eq(str![[r#"
error: there is no wtctl for FreeBSD on amd64; to build it from source, see https://github.com/wtctl-dev/wtctl#building-from-source

"#]]);
}
