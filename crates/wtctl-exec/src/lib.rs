//! Running external programs. This is the only place a process is started.
//!
//! It does not know what the programs are for, and it does not print.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// What the standard streams of a program lead to.
#[derive(Debug)]
pub struct Streams {
    pub input: Stdio,
    pub output: Stdio,
    pub error: Stdio,
}

/// Starts a program that outlives both this process and the terminal, and does
/// not wait for it. It gets the environment of this process, but none of its
/// open files.
pub fn start_detached(
    program: &Path,
    args: &[&OsStr],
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
        .current_dir(directory)
        .stdin(streams.input)
        .stdout(streams.output)
        .stderr(streams.error);
    wtctl_platform::detach(&mut command);
    command.spawn()
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::os::fd::AsRawFd;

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
        let mut child = start_detached(Path::new("cat"), &[], Path::new("/"), streams).unwrap();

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
        let mut child = start_detached(Path::new("sh"), &args, Path::new("/"), streams).unwrap();

        assert!(child.wait().unwrap().success());
    }
}
