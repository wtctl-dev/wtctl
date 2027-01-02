mod launchd;
mod systemd;

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::directories::{absolute, config_home, create_private};
use crate::{ClaimError, Directories};

/// What it takes to have the service manager of this system start the server at
/// login. It is only described here, because this crate starts no programs.
#[derive(Debug)]
pub struct Registration {
    /// Auto-start is on for as long as this file exists.
    pub file: PathBuf,
    /// Fails when the service manager cannot be reached. Changes nothing.
    pub check: Invocation,
    /// Makes the file known, so that the server starts at the next login.
    pub enable: Vec<Invocation>,
    pub start: Vec<Invocation>,
    /// Stops the server, and any start of it that is still to come.
    pub stop: Vec<Invocation>,
    /// Stops the server and undoes `enable`, while the file is still there.
    pub disable: Vec<Invocation>,
    /// Makes it known that the file is gone.
    pub forget: Vec<Invocation>,
    describe: fn(&Service) -> Result<Content, ContentError>,
    /// Finds the value of a variable in the text of a file.
    variable: fn(&str, &str) -> Option<String>,
}

/// A program and its arguments.
#[derive(Debug)]
pub struct Invocation {
    pub program: &'static str,
    pub args: Vec<OsString>,
    pub harmless: Harmless,
}

/// Which failures of a program do not matter.
#[derive(Debug, Clone, Copy)]
pub enum Harmless {
    None,
    /// The one exit status that means there was nothing to do.
    Status(i32),
    /// Every one, because the next program shows whether there is a problem.
    All,
}

/// What the file of a registration holds.
#[derive(Debug)]
pub struct Content {
    pub text: String,
    /// The parts of the text that name the program and its directories.
    essentials: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error(
        "{} cannot be written to the file of a service: it is not plain text",
        path.display()
    )]
    NotText { path: PathBuf },
    #[error("systemd cannot run {program}: the path holds a quote or a backslash")]
    Unrunnable { program: String },
    #[error(transparent)]
    Directory(#[from] ClaimError),
}

/// What the file of a registration says about the server.
struct Service {
    program: String,
    log: String,
    /// The service manager does not know the variables of the user's shell, and
    /// may have others. So both are always given.
    state_home: String,
    runtime_dir: String,
    /// Where the user keeps settings, when the shell names a folder for them.
    config_home: Option<String>,
}

impl Registration {
    /// There is none when nothing says where the user keeps such a file.
    ///
    /// The place depends on `HOME` alone. Other variables can differ between
    /// two shells of one user, and then one would not see what the other did.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let home = absolute(std::env::var_os("HOME"))?;
        Some(if cfg!(target_os = "macos") {
            launchd::registration(&home, rustix::process::geteuid().as_raw())
        } else {
            systemd::registration(&home)
        })
    }

    /// The content of the file for a server that runs `program` and uses
    /// `directories`.
    pub fn content(
        &self,
        program: &Path,
        directories: &Directories,
    ) -> Result<Content, ContentError> {
        // systemd ignores the path of a log that has `..` in it. Only a
        // directory that exists can be resolved.
        create_private(&directories.state)?;
        let state = fs::canonicalize(&directories.state).map_err(|source: io::Error| {
            ClaimError::Create {
                path: directories.state.clone(),
                source,
            }
        })?;
        let [(_, state_home), (_, runtime_dir)] = directories.variables();

        (self.describe)(&Service {
            program: text(program)?,
            log: text(&state.join("server.log"))?,
            state_home: text(state_home)?,
            runtime_dir: text(runtime_dir)?,
            config_home: config_home().as_deref().map(text).transpose()?,
        })
    }

    /// The directories of the server that a file with this `text` starts, if it
    /// names them.
    #[must_use]
    pub fn directories(&self, text: &str) -> Option<Directories> {
        Directories::from_variables(
            &(self.variable)(text, "XDG_STATE_HOME")?,
            &(self.variable)(text, "XDG_RUNTIME_DIR")?,
        )
    }
}

impl Content {
    /// Whether a file that holds `text` runs the same program with the same
    /// directories. Everything else in it may differ: another version wrote it,
    /// or the user has changed it.
    #[must_use]
    pub fn fits(&self, text: &str) -> bool {
        self.essentials.iter().all(|part| text.contains(part))
    }
}

impl Invocation {
    fn new<const N: usize>(program: &'static str, args: [&str; N]) -> Self {
        Self {
            program,
            args: args.into_iter().map(OsString::from).collect(),
            harmless: Harmless::None,
        }
    }

    fn unless(self, harmless: Harmless) -> Self {
        Self { harmless, ..self }
    }
}

/// Neither kind of file can hold a control character, and a line break would
/// even start a setting of its own.
fn text(path: &Path) -> Result<String, ContentError> {
    path.to_str()
        .filter(|path| !path.contains(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| ContentError::NotText {
            path: path.to_owned(),
        })
}
