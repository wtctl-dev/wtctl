//! Running external programs. This is the only place a process is started.
//!
//! It does not know what the programs are for, and it does not print.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Output, Stdio};

use tokio::io::AsyncWriteExt;

/// What the standard streams of a program lead to.
#[derive(Debug)]
pub struct Streams {
    pub input: Stdio,
    pub output: Stdio,
    pub error: Stdio,
}

/// Starts a program that outlives both this process and the terminal, and does
/// not wait for it. It gets the environment of this process with `variables`
/// set, but none of its open files.
pub fn start_detached(
    program: &Path,
    args: &[&OsStr],
    variables: &[(&str, &Path)],
    directory: &Path,
    streams: Streams,
) -> io::Result<Child> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this crate is where programs are started"
    )]
    let mut command = Command::new(program);
    command
        .args(args)
        .envs(variables.iter().copied())
        .current_dir(directory)
        .stdin(streams.input)
        .stdout(streams.output)
        .stderr(streams.error);
    wtctl_platform::detach(&mut command);
    command.spawn()
}

/// How a program has ended.
#[derive(Debug)]
pub struct Ended {
    pub status: ExitStatus,
    /// What it wrote on standard error.
    pub error: String,
}

/// Runs a program, and waits for it to end.
pub async fn run(program: &str, args: &[OsString]) -> io::Result<Ended> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this crate is where programs are started"
    )]
    let output = tokio::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?
        .wait_with_output()
        .await?;
    Ok(Ended {
        status: output.status,
        error: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Runs a program in `directory`, and waits for it to end. It gets the
/// environment of this process, changed as `variables` says.
pub async fn run_in(
    directory: &Path,
    program: &str,
    args: &[impl AsRef<OsStr>],
    variables: &[(&str, Option<&str>)],
) -> io::Result<Output> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this crate is where programs are started"
    )]
    let mut command = tokio::process::Command::new(program);
    change_environment(command.as_std_mut(), variables.iter().copied());
    command
        .args(args)
        .current_dir(directory)
        .stdin(Stdio::null())
        .output()
        .await
}

/// Runs a program in `directory`, and waits for it to end. It has no input, and all that it
/// prints goes to the standard error of this process. It gets the environment of this process,
/// changed as `variables` says.
pub async fn run_on_stderr<'a>(
    program: &Path,
    directory: &Path,
    variables: impl IntoIterator<Item = (&'a str, Option<&'a OsStr>)>,
) -> io::Result<ExitStatus> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this crate is where programs are started"
    )]
    let mut command = tokio::process::Command::new(program);
    // A shell sets it when somebody changes the folder, and programs rely on it.
    command.env("PWD", directory);
    change_environment(command.as_std_mut(), variables);
    command
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(io::stderr())
        .stderr(Stdio::inherit())
        .status()
        .await
}

/// Runs a program that reads `input`, and waits for it to end. It gets the environment of
/// this process, changed as `variables` says.
pub async fn run_with_input(
    program: &str,
    args: &[&str],
    variables: &[(&str, Option<&str>)],
    input: &str,
) -> io::Result<Output> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this crate is where programs are started"
    )]
    let mut command = tokio::process::Command::new(program);
    change_environment(command.as_std_mut(), variables.iter().copied());
    let mut child = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    let write = async move {
        match stdin {
            Some(mut stdin) => stdin.write_all(input.as_bytes()).await,
            None => Ok(()),
        }
    };
    // The program can print before it has read everything, so both happen at once.
    let (written, output) = tokio::join!(write, child.wait_with_output());
    match written {
        // It ended without reading everything. How it ended says why.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {}
        written => written?,
    }
    output
}

/// Runs a program in the place of this process. It gets the environment of this
/// process, changed as `variables` says, and is looked for on the `PATH` in there.
/// Returns only when the program cannot be run.
#[must_use]
pub fn replace_with<'a>(
    program: &OsStr,
    args: &[OsString],
    variables: impl IntoIterator<Item = (&'a str, Option<&'a OsStr>)>,
) -> io::Error {
    #[expect(
        clippy::disallowed_methods,
        reason = "this crate is where programs are started"
    )]
    let mut command = Command::new(program);
    command.args(args);
    change_environment(&mut command, variables);
    wtctl_platform::replace(&mut command)
}

/// Sets each variable to its value, or removes it when it has none.
fn change_environment<'a>(
    command: &mut Command,
    variables: impl IntoIterator<Item = (&'a str, Option<impl AsRef<OsStr>>)>,
) {
    for (name, value) in variables {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::os::fd::AsRawFd;
    use std::os::unix::process::ExitStatusExt;

    use rustix::io::{FdFlags, fcntl_setfd};
    use rustix::process::{Pid, getpgid};

    use super::*;

    /// A mistake here would show only when a terminal is closed.
    #[test]
    fn a_detached_program_has_a_process_group_of_its_own() {
        let streams = Streams {
            input: Stdio::piped(),
            output: Stdio::null(),
            error: Stdio::null(),
        };
        // It runs until its input is closed.
        let mut child =
            start_detached(Path::new("cat"), &[], &[], Path::new("/"), streams).unwrap();

        let pid = Pid::from_child(&child);
        let group = getpgid(Some(pid));
        child.wait().unwrap();

        assert_eq!(group, Ok(pid));
    }

    #[test]
    fn a_detached_program_gets_no_open_files() {
        let file = File::open("/dev/null").unwrap();
        // As if this process had inherited the file from its caller.
        fcntl_setfd(&file, FdFlags::empty()).unwrap();

        let streams = Streams {
            input: Stdio::null(),
            output: Stdio::null(),
            error: Stdio::null(),
        };
        let script = format!("test ! -e /dev/fd/{}", file.as_raw_fd());
        let args = [OsStr::new("-c"), OsStr::new(&script)];
        let mut child =
            start_detached(Path::new("sh"), &args, &[], Path::new("/"), streams).unwrap();

        assert!(child.wait().unwrap().success());
    }
    #[tokio::test]
    async fn a_program_is_run_to_its_end() {
        let args = ["-c", "echo out; echo wrong >&2; exit 3"].map(OsString::from);
        let ended = run("sh", &args).await.unwrap();
        assert_eq!(ended.status.code(), Some(3));
        assert_eq!(ended.error, "wrong\n");

        let missing = run("/nonexistent/program", &[]).await;
        assert_eq!(missing.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_program_is_run_in_a_folder_with_its_variables() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("here"), "").unwrap();

        // Cargo sets `CARGO_MANIFEST_DIR` for a test.
        let script = "ls; echo $ADDED ${CARGO_MANIFEST_DIR-removed}; echo wrong >&2; exit 3";
        let variables = [("ADDED", Some("added")), ("CARGO_MANIFEST_DIR", None)];
        let output = run_in(directory.path(), "sh", &["-c", script], &variables)
            .await
            .unwrap();

        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout, b"here\nadded removed\n");
        assert_eq!(output.stderr, b"wrong\n");
    }

    #[tokio::test]
    async fn the_ways_in_which_a_program_file_can_end_differ() {
        let directory = tempfile::tempdir().unwrap();
        let run = async |name: &str, text: &str| {
            let program = directory.path().join(name);
            // If this process wrote the file, a test that starts a program at that moment could
            // keep it open, and it could not be run.
            let write = [
                "-c",
                "printf %s \"$1\" > \"$2\"; chmod +x \"$2\"",
                "sh",
                text,
                name,
            ];
            let written = run_in(directory.path(), "sh", &write, &[]).await.unwrap();
            assert!(written.status.success());
            let variables = [("ADDED", Some(OsStr::new("added")))];
            run_on_stderr(&program, directory.path(), variables).await
        };

        // It would wait here for good if it could read what this process can.
        let script = "#!/bin/sh\ncat; test \"$ADDED $PWD\" = \"added $(pwd)\" && exit 3";
        let ended = run("exit", script).await.unwrap();
        assert_eq!((ended.code(), ended.signal()), (Some(3), None));
        let ended = run("signal", "#!/bin/sh\nkill -9 $$").await.unwrap();
        assert_eq!((ended.code(), ended.signal()), (None, Some(9)));

        let failed = run("interpreter", "#!/no/such/program\n").await;
        let failed = failed.unwrap_err();
        assert!(!wtctl_platform::is_unknown_program(&failed), "{failed}");
        if cfg!(target_os = "linux") {
            let failed = run("text", "exit 0\n").await.unwrap_err();
            assert!(wtctl_platform::is_unknown_program(&failed), "{failed}");
        }
    }

    #[tokio::test]
    async fn a_program_reads_its_input_while_its_output_is_read() {
        // More than a pipe holds, in both directions.
        let input = "line\n".repeat(100_000);
        let output = run_with_input("cat", &[], &[], &input).await.unwrap();
        assert!(output.status.success());
        assert!(output.stdout == input.as_bytes());

        let ended = run_with_input("sh", &["-c", "exit 3"], &[], &input).await;
        assert_eq!(ended.unwrap().status.code(), Some(3));
    }
}
