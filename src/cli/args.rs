use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use wtctl_model::{Scope, VariableName};

use super::error::{Advice, Error};
use super::output::Format;

#[derive(Parser)]
#[command(name = "wtctl", about, disable_help_subcommand = true)]
struct Cli {
    /// Print the result as one JSON document
    #[arg(long, global = true)]
    json: bool,

    /// With --json, indent the document for a person to read
    // Not `requires = "json"`: clap checks that rule before it joins the
    // flags given on either side of the command, so it would reject
    // `wtctl --json version --formatted`.
    #[arg(long, global = true)]
    formatted: bool,

    /// Print the version of wtctl
    #[arg(short = 'V', long)]
    version: bool,

    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Subcommand)]
enum CliCommand {
    #[command(flatten)]
    Run(Command),

    /// Print help for wtctl or for a command
    // It replaces clap's own `help` command, which takes `--json` for the
    // name of a command.
    Help {
        /// The command to print help for
        command: Vec<String>,
    },
}

#[derive(Subcommand)]
pub(super) enum Command {
    /// Print the version of wtctl
    Version,

    /// Create the project config, `wtctl.yaml`, at the root of the worktree
    Init {
        /// The branch that new work starts from. Without it, this is the
        /// default branch of `origin`, or `main` when git knows none
        #[arg(long, value_name = "NAME")]
        base_branch: Option<String>,
    },

    /// Give the current worktree an environment
    Attach {
        /// Attach a copy of an attached worktree too, to an environment of its
        /// own
        #[arg(long = "override")]
        even_a_copy: bool,

        /// Make this worktree use a config of its own, such as one with changes
        /// to try out, in place of the one on the base branch
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,

        /// Make this worktree use the config on the base branch again
        #[arg(long, conflicts_with = "config")]
        default_config: bool,
    },

    /// Remove the environment of the current worktree
    Detach,

    /// Print the environment of the current worktree
    Status {
        /// Print every worktree of the project, and the environments that none
        /// of them has
        #[arg(long)]
        all: bool,
    },

    /// Print the environment variables of a namespace
    Env {
        /// The namespace. Without it, this is the one whose folder holds the
        /// current folder
        #[arg(long, value_name = "NAME")]
        namespace: Option<String>,
    },

    /// Run a program with the environment variables of a namespace
    ///
    /// The program takes the place of wtctl. What follows its name is passed to
    /// it, also what looks like a flag of wtctl.
    Exec {
        /// The namespace. Without it, this is the one whose folder holds the
        /// current folder
        #[arg(long, value_name = "NAME")]
        namespace: Option<String>,

        /// The program, and its arguments
        // One list, because clap would look for flags of wtctl between a
        // program and arguments of their own.
        #[arg(required = true, trailing_var_arg = true, value_name = "PROGRAM")]
        command: Vec<OsString>,
    },

    /// Open your shell with the environment variables of a namespace
    Shell {
        /// The namespace. Without it, this is the one whose folder holds the
        /// current folder
        #[arg(long, value_name = "NAME")]
        namespace: Option<String>,
    },

    /// Replace the generated values of the current worktree's environment
    ///
    /// Without a namespace, this replaces the values of all of them, whichever
    /// folder it is run in. A value that the config no longer asks for is
    /// removed. Running programs keep the old values until they are started
    /// again, and may then be unable to read data that was made with an old one.
    Rotate(Rotate),

    /// Check the project config, and print every problem in it
    Validate,

    /// Run the server in the foreground until it is stopped
    Server {
        #[command(subcommand)]
        command: Option<ServerCommand>,
    },
}

#[derive(Args)]
pub(super) struct Rotate {
    /// The one variable whose value to replace. It needs `--namespace`
    name: Option<String>,

    /// The namespace. Without it, the values of every namespace are replaced
    #[arg(long, value_name = "NAME")]
    namespace: Option<String>,
}

impl Rotate {
    pub(super) fn scope(self) -> Result<Scope, Error> {
        match (self.name, self.namespace) {
            (None, None) => Ok(Scope::Environment),
            (None, Some(namespace)) => Ok(Scope::Namespace(namespace)),
            (Some(name), Some(namespace)) => Ok(Scope::Variable(VariableName { namespace, name })),
            // The folder does not decide whose value is thrown away.
            (Some(name), None) => Err(Error::Usage {
                message: format!(
                    "`{name}` needs a namespace; run `wtctl rotate {name} --namespace <name>`"
                ),
                advice: Advice::Hint(
                    "For more information, try 'wtctl rotate --help'.\n".to_owned(),
                ),
            }),
        }
    }
}

#[derive(Subcommand)]
pub(super) enum ServerCommand {
    /// Start a server that keeps running after the terminal is closed
    Start,

    /// Print whether the server is running, its version and its socket
    Status,

    /// Stop the server, and wait until it has exited
    Stop,

    /// Stop the server, whatever its version, and start a new one
    Restart,

    /// Print whether the server starts at login, or turn that on or off
    AutoStart {
        /// Leave it out to change nothing
        switch: Option<Switch>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub(super) enum Switch {
    On,
    Off,
}

pub(super) enum Request {
    Help(String),
    Run(Command, Format),
}

pub(super) fn parse(args: &[OsString]) -> Result<Request, Error> {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            return Ok(Request::Help(error.render().to_string()));
        }
        Err(error) => return Err(usage(&error)),
    };

    if cli.formatted && !cli.json {
        return Err(usage(&Cli::command().error(
            ErrorKind::MissingRequiredArgument,
            "'--formatted' can only be used with '--json'",
        )));
    }
    let format = Format::from_flags(cli.json, cli.formatted);

    match cli.command {
        Some(CliCommand::Help { command }) => help(&command).map(Request::Help),
        Some(CliCommand::Run(_)) | None if cli.version => {
            Ok(Request::Run(Command::Version, format))
        }
        Some(CliCommand::Run(command)) => Ok(Request::Run(command, format)),
        None => Err(Error::Usage {
            message: "no command was given".to_owned(),
            advice: Advice::Help(Cli::command().render_help().to_string()),
        }),
    }
}

/// The format to report a failure in when the command line did not parse, so
/// that a caller who asked for JSON always gets it. A flag given a value, as in
/// `--json=true`, is an error, but still asks for JSON. The flags of a program
/// that wtctl was to run do not.
pub(super) fn requested_format(args: &[OsString]) -> Format {
    let mut command = None;
    let mut is_value = false;
    let own: Vec<_> = args
        .iter()
        .skip(1)
        .map(|arg| arg.to_string_lossy())
        .take_while(|arg| {
            let is_word = !is_value && !arg.starts_with('-');
            is_value = arg == "--namespace";
            let is_program = is_word && command.as_deref() == Some("exec");
            if is_word && command.is_none() {
                command = Some(arg.clone());
            }
            arg != "--" && !is_program
        })
        .collect();
    let given = |flag| own.iter().any(|arg| arg.split('=').next() == Some(flag));
    Format::from_flags(given("--json"), given("--formatted"))
}

fn help(path: &[String]) -> Result<String, Error> {
    let mut root = Cli::command();
    root.build();

    let mut command = &root;
    for name in path {
        command = match command.find_subcommand(name) {
            Some(found) => found,
            None => {
                return Err(usage(&command.clone().error(
                    ErrorKind::InvalidSubcommand,
                    format!("unrecognized subcommand '{name}'"),
                )));
            }
        };
    }
    Ok(command.clone().render_help().to_string())
}

/// Splits what clap renders, which is a message, a blank line, then a tip
/// and the usage. The message itself can take several lines, for example to
/// list the arguments that are missing.
fn usage(error: &clap::Error) -> Error {
    let text = error.render().to_string();
    let (message, hint) = text.split_once("\n\n").unwrap_or((&text, ""));
    let message = message.strip_prefix("error: ").unwrap_or(message);

    Error::Usage {
        message: message.lines().map(str::trim).collect::<Vec<_>>().join(" "),
        advice: Advice::Hint(hint.to_owned()),
    }
}
