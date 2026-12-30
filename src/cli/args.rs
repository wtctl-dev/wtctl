use std::ffi::OsString;
use std::path::PathBuf;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use wtctl_model::{NotAVaultName, VaultName};
use wtctl_skill::Harness;

use super::error::{Advice, Error};
use super::output::Format;

/// The help of the flag `--namespace`, which is the same for every command.
const NAMESPACE: &str = "The namespace. Without it, this is the root namespace, the one whose \
    folder is `.`. In the folder of another one, it is needed";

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

    /// Create the project config, `wtctl.yaml`, and the folders of the hooks, at
    /// the root of the worktree, and tell coding agents to use wtctl
    Init {
        /// The branch that new work starts from. Without it, this is the
        /// default branch of `origin`, or `main` when git knows none
        #[arg(long, value_name = "NAME")]
        base_branch: Option<String>,

        /// Do not add an instruction to `AGENTS.md`, and to a `CLAUDE.md` that
        /// does not import it
        #[arg(long)]
        no_agent_instructions: bool,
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

        #[command(flatten)]
        hooks: Hooks,
    },

    /// Get another worktree, on a branch and with an environment
    ///
    /// It takes a worktree that `wtctl detach` has given back, with its installed
    /// dependencies and build caches, or creates one when none is free. The current worktree
    /// stays as it is. A branch that is there, here or on `origin`, is checked out as it is.
    /// Any other name is that of a new branch.
    ///
    /// It never fetches. To start from the newest state of a remote, run `git fetch`, and give
    /// `--from origin/main`.
    Lease {
        /// The branch to work on
        branch: String,

        /// Start the new branch from this one, such as `release-2` or `origin/main`. Without
        /// it, that is the base branch
        #[arg(long, value_name = "BRANCH")]
        from: Option<String>,

        #[command(flatten)]
        hooks: Hooks,
    },

    /// Remove the environment of the current worktree
    ///
    /// It lists what goes with the environment, and asks first. Without a terminal to ask
    /// on, it needs `--yes`.
    ///
    /// It runs the `before-destroy` hooks of the project while everything is still there, and
    /// removes nothing when one of them fails. When the environment is gone, it runs the
    /// `after-destroy` hooks.
    ///
    /// A worktree that `wtctl lease` has created is then free for the next lease, without a
    /// branch. With unfinished work in it, such as uncommitted changes, it stays as it is, and
    /// is not handed out.
    Detach {
        #[command(flatten)]
        confirmation: Confirmation,

        /// Run no hooks, such as when one of them is broken. What they would have cleaned up
        /// stays behind
        #[arg(long)]
        no_hooks: bool,
    },

    /// Remove environments by their IDs, such as those of deleted worktrees
    ///
    /// It works in any folder, also outside a repository. It removes what `wtctl
    /// detach` would, and changes no file in any worktree. It runs no hooks. It
    /// refuses an environment that a worktree of the repository it runs in still
    /// has. `wtctl status --all` lists those that no worktree there has.
    ///
    /// It lists what goes with the environments, and asks once for all of them.
    /// Without a terminal to ask on, it needs `--yes`.
    Cleanup {
        /// The IDs of the environments
        #[arg(required = true, value_name = "ID")]
        environments: Vec<String>,

        #[command(flatten)]
        confirmation: Confirmation,
    },

    /// Stop the containers of the current worktree's environment, and keep their data
    ///
    /// Nothing is lost, and every port stays the same. `wtctl attach`, `exec`, `shell` and
    /// `rotate` start the containers again. An app that runs in the worktree goes on, without
    /// its databases.
    ///
    /// It does not touch what wtctl does not run, such as a database on a Postgres server.
    Suspend(Suspend),

    /// Print the environment of the current worktree
    Status {
        /// Print every worktree of the project, and the environments that none
        /// of them has
        #[arg(long)]
        all: bool,
    },

    /// Print the environment variables of a namespace
    Env {
        #[command(flatten)]
        target: Target,
    },

    /// Run a program with the environment variables of a namespace
    ///
    /// The program takes the place of wtctl. What follows its name is passed to
    /// it, also what looks like a flag of wtctl.
    Exec {
        #[command(flatten)]
        target: Target,

        /// The program, and its arguments
        // One list, because clap would look for flags of wtctl between a
        // program and arguments of their own.
        #[arg(required = true, trailing_var_arg = true, value_name = "PROGRAM")]
        command: Vec<OsString>,
    },

    /// Open your shell with the environment variables of a namespace
    Shell {
        #[command(flatten)]
        target: Target,
    },

    /// Replace the generated values of a namespace
    ///
    /// A value that the config no longer asks for is removed. Running programs
    /// keep the old values until they are started again, and may then be unable to
    /// read data that was made with an old one.
    Rotate(Rotate),

    /// Store, list and remove the project's own secrets, such as API keys
    ///
    /// A variable of the config refers to one as `${vault.NAME}`. Every worktree and
    /// clone whose config has the ID of the project gets the same values, unless its
    /// environment has one of its own. They are kept encrypted on this machine.
    Vault {
        #[command(subcommand)]
        command: VaultCommand,
    },

    /// Print the JSON Schema of the project config, which describes every setting
    ///
    /// It works in any folder, and belongs to this version of wtctl. `wtctl
    /// validate` also checks what a schema cannot, such as whether a folder
    /// exists.
    Schema,

    /// Check the project config, and print every problem in it
    Validate,

    /// Install the skill that teaches coding agents to use wtctl, or remove it
    ///
    /// The skill belongs to this machine, not to a project. These commands work in any
    /// folder, and need no server.
    Skill {
        #[command(subcommand)]
        command: SkillCommand,
    },

    /// Run the server in the foreground until it is stopped
    Server {
        #[command(subcommand)]
        command: Option<ServerCommand>,
    },
}

// Not a doc comment, which clap would take for the help of the command.
// Every command that asks before it destroys something has it.
#[derive(Clone, Copy, Args)]
pub(super) struct Confirmation {
    /// Do not ask, and go on
    #[arg(short, long)]
    pub(super) yes: bool,
}

#[derive(Args)]
pub(super) struct Suspend {
    /// Do so in the worktree that has this branch checked out, in place of the current one.
    /// `wtctl status --all` shows the branch of each
    pub(super) branch: Option<String>,

    /// Do so in every worktree of the repository but the current one, also where somebody is
    /// at work
    #[arg(long, conflicts_with = "branch")]
    pub(super) others: bool,
}

// Every command that runs create hooks has it.
#[derive(Clone, Copy, Args)]
pub(super) struct Hooks {
    /// Run no hooks this time. Those that are due stay so, and the next `wtctl attach` runs
    /// them
    #[arg(long)]
    pub(super) no_hooks: bool,
}

// Whose variables a command gives to somebody.
#[derive(Args)]
pub(super) struct Target {
    #[arg(long, value_name = "NAME", help = NAMESPACE)]
    pub(super) namespace: Option<String>,

    /// The variant of the namespace, such as one for tests. Without it, the
    /// variables have their default values
    #[arg(long, value_name = "NAME")]
    pub(super) variant: Option<String>,
}

#[derive(Args)]
pub(super) struct Rotate {
    /// The one variable whose value to replace. Without it, every value of the
    /// namespace is replaced
    pub(super) name: Option<String>,

    #[arg(long, value_name = "NAME", help = NAMESPACE)]
    pub(super) namespace: Option<String>,

    /// Replace the values of every namespace, also of those that the config no
    /// longer has
    #[arg(long, conflicts_with_all = ["name", "namespace"])]
    pub(super) all: bool,
}

#[derive(Subcommand)]
pub(super) enum VaultCommand {
    /// Store a value, or every one that the config refers to and that is missing
    ///
    /// It asks for the value on the terminal, and shows nothing of what is typed. When
    /// standard input is not a terminal, the value is all that comes from there, without
    /// a line break at its end. A value of several lines, such as a private key, has to
    /// come from there. A value that is stored already is overwritten.
    Set {
        /// The name of the value. Without it, wtctl asks for each one that the project
        /// does not have
        name: Option<VaultName>,

        /// Store the value only for the environment of the current worktree, where it
        /// takes the place of the project's. It is removed with the environment, as by
        /// `wtctl detach`
        #[arg(long, requires = "name")]
        environment: bool,
    },

    /// Print the name of every value that is stored or that the config refers to,
    /// whether it is missing, and whether it is that of the project or of the
    /// environment of the current worktree
    List,

    /// Remove a value
    Remove {
        /// The name of the value
        name: VaultName,

        /// Remove only the value that the environment of the current worktree has of
        /// its own, and so go back to that of the project
        #[arg(long)]
        environment: bool,
    },
}

#[derive(Subcommand)]
pub(super) enum SkillCommand {
    /// Install the skill for the agents that you tick in a list, and remove it for the
    /// others
    ///
    /// With `--agents`, it shows no list and removes nothing. Either way, it brings every
    /// installed skill up to date.
    Install {
        /// Install the skill for these agents, separated by commas
        #[arg(long, value_name = "NAMES", value_delimiter = ',', value_parser = harness())]
        agents: Option<Vec<&'static Harness>>,
    },

    /// Remove the skill
    ///
    /// Several agents read the same folder. When the skill is removed for one of them, it
    /// is removed for all of them.
    Remove(SkillRemove),
}

#[derive(Args)]
#[group(required = true, multiple = false)]
pub(super) struct SkillRemove {
    /// Remove the skill for these agents, separated by commas
    #[arg(long, value_name = "NAMES", value_delimiter = ',', value_parser = harness())]
    pub(super) agents: Option<Vec<&'static Harness>>,

    /// Remove the skill for every agent
    #[arg(long)]
    pub(super) all: bool,
}

/// Help and errors list the names that it takes.
fn harness() -> impl TypedValueParser<Value = &'static Harness> {
    let names = Harness::all().iter().map(|harness| harness.name);
    PossibleValuesParser::new(names).try_map(|name| name.parse::<&'static Harness>())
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

    /// Print every environment the server knows, of every project, with where
    /// each was last attached
    Environments,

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
        Err(error) if quotes_arguments(&error) && is_vault_set(args) => {
            return Err(vault_set_usage());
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

fn quotes_arguments(error: &clap::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::UnknownArgument | ErrorKind::ValueValidation | ErrorKind::TooManyValues
    )
}

fn is_vault_set(args: &[OsString]) -> bool {
    // No flag of these commands takes a value.
    let words = args.iter().skip(1).filter_map(|arg| arg.to_str());
    let mut words = words.filter(|arg| !arg.starts_with('-'));
    words.next() == Some("vault") && words.next() == Some("set")
}

/// What clap says quotes the argument that is wrong, and here that is easily the
/// secret itself.
fn vault_set_usage() -> Error {
    Error::Usage {
        message: format!(
            "`wtctl vault set` takes only the name of a value, and asks for the value itself or \
             reads it from standard input; {NotAVaultName}"
        ),
        advice: Advice::Hint(
            "Usage: wtctl vault set [OPTIONS] [NAME]\n\nFor more information, try '--help'.\n"
                .to_owned(),
        ),
    }
}

/// The error for a text that git does not accept as the name of a branch.
pub(super) fn not_a_branch_name(text: &str) -> Error {
    Error::Usage {
        message: format!("{text:?} cannot be the name of a branch"),
        advice: Advice::Hint(
            "Usage: wtctl lease [OPTIONS] <BRANCH>\n\nFor more information, try '--help'.\n"
                .to_owned(),
        ),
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
            is_value = arg == "--namespace" || arg == "--variant";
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An agent runs what the skill says, so the skill must not name a command or a flag that
    /// is gone.
    #[test]
    fn every_command_in_the_skill_exists() {
        let code: Vec<_> = wtctl_skill::TEXT.split('`').skip(1).step_by(2).collect();
        let commands: Vec<_> = code
            .iter()
            .filter(|code| code.starts_with("wtctl "))
            .collect();
        assert_ne!(commands.len(), 0);

        for command in commands {
            let args: Vec<_> = command.split_whitespace().map(OsString::from).collect();
            if let Err(error) = parse(&args) {
                panic!("`{command}`: {error}");
            }
        }
        // Without its command, nothing can check a flag.
        assert_eq!(code.iter().find(|code| code.starts_with('-')), None);
    }
}
