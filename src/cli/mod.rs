//! The commands a person or an agent runs, and their human and JSON output.
//!
//! All printing happens here, in `output`. This module never uses `server`:
//! what the two share lives in `orchestrator` and `protocol`.

mod about;
mod args;
mod attach;
mod auto_start;
mod cleanup;
mod client;
mod config;
mod confirm;
mod copies;
mod detach;
mod detach_lock;
mod env;
mod env_files;
mod environment_lock;
mod environments;
mod error;
mod exec;
mod folder;
mod git;
mod hooks;
mod init;
mod lease;
mod newer_version;
mod output;
mod pool;
mod resources;
mod rotate;
mod schema;
mod server;
mod service;
mod shown_suspension;
mod skill;
mod state;
mod status;
mod suspend;
mod table;
mod time;
mod validate;
mod vault;
mod version;
mod worktreeinclude;

use std::ffi::OsString;
use std::fmt::Display;
use std::process::ExitCode;

use serde::Serialize;
use wtctl_model::ErrorCode;

use args::{Command, Request, ServerCommand, SkillCommand, Switch, VaultCommand};
use attach::Attach;
use cleanup::Cleanup;
use detach::Detach;
use env::Env;
use error::Error;
use init::Init;
use lease::Lease;
use output::{Format, Warning};
use rotate::Rotate;
use service::AutoStart;

/// What is left to do once the CLI has run.
pub(crate) enum Outcome {
    Exit(ExitCode),
    /// Run the server, then report how it ended with `server_ended`.
    RunServer(Format),
}

/// Runs the command that `args` names. `args` starts with the name of the
/// program.
pub(crate) async fn run(args: &[OsString]) -> Outcome {
    let (command, format) = match args::parse(args) {
        Ok(Request::Run(command, format)) => (command, format),
        Ok(Request::Help(text)) => return Outcome::Exit(output::help(&text)),
        Err(error) => {
            return Outcome::Exit(output::failure(&error, args::requested_format(args)));
        }
    };

    Outcome::Exit(match command {
        Command::Version => output::success(&version::Version::current(), format),
        Command::Init {
            base_branch,
            no_agent_instructions,
        } => {
            let created = init::init(base_branch, no_agent_instructions);
            report_with_warnings(created.await, Init::warnings, format)
        }
        Command::Attach {
            even_a_copy,
            config,
            default_config,
            hooks,
        } => {
            let attached = attach::attach(even_a_copy, config.as_deref(), default_config, hooks);
            report_with_warnings(attached.await, Attach::warnings, format)
        }
        Command::Lease {
            branch,
            from,
            hooks,
        } => {
            let leased = lease::lease(&branch, from.as_deref(), hooks);
            report_with_warnings(leased.await, Lease::warnings, format)
        }
        Command::Detach {
            confirmation,
            no_hooks,
        } => {
            let detached = detach::detach(confirmation, args::Hooks { no_hooks });
            report_with_warnings(detached.await, Detach::warnings, format)
        }
        Command::Cleanup {
            environments,
            confirmation,
        } => {
            let cleaned_up = cleanup::cleanup(environments, confirmation);
            report_with_warnings(cleaned_up.await, Cleanup::warnings, format)
        }
        Command::Suspend(args) => report(suspend::suspend(args).await, format),
        Command::Status { all: false } => report(status::current().await, format),
        Command::Status { all: true } => report(status::all().await, format),
        Command::Env { target } => {
            report_with_warnings(env::env(target).await, Env::warnings, format)
        }
        Command::Exec { target, command } => {
            output::failure(&exec::exec(target, command).await, format)
        }
        Command::Shell { target } => output::failure(&exec::shell(target).await, format),
        Command::Rotate(args) => {
            report_with_warnings(rotate::rotate(args).await, Rotate::warnings, format)
        }
        Command::Vault { command } => match command {
            VaultCommand::Set { name, environment } => {
                report(vault::set(name, environment).await, format)
            }
            VaultCommand::List => report(vault::list_values().await, format),
            VaultCommand::Remove { name, environment } => {
                report(vault::remove(name, environment).await, format)
            }
        },
        Command::Schema => output::success(&schema::schema(), format),
        Command::Validate => report(validate::validate().await, format),
        Command::Skill { command } => match command {
            SkillCommand::Install { agents } => report(skill::install(agents).await, format),
            SkillCommand::Remove(which) => report(skill::remove(which), format),
        },
        Command::Server { command: None } => return Outcome::RunServer(format),
        Command::Server {
            command: Some(command),
        } => match command {
            ServerCommand::Start => report(server::start().await, format),
            ServerCommand::Status => report(server::status().await, format),
            ServerCommand::Stop => report(server::stop().await, format),
            ServerCommand::Restart => report(server::restart().await, format),
            ServerCommand::Environments => report(environments::all().await, format),
            ServerCommand::AutoStart { switch: None } => {
                output::success(&AutoStart::current(), format)
            }
            ServerCommand::AutoStart {
                switch: Some(Switch::On),
            } => report(auto_start::turn_on().await, format),
            ServerCommand::AutoStart {
                switch: Some(Switch::Off),
            } => report(auto_start::turn_off().await, format),
        },
    })
}

/// Reports how the server that `Outcome::RunServer` asked for has ended.
pub(crate) fn server_ended(ended: Result<(), (ErrorCode, String)>, format: Format) -> ExitCode {
    match ended {
        Ok(()) => output::nothing(format),
        Err((code, message)) => output::failure(&Error::Server { code, message }, format),
    }
}

fn report<T: Display + Serialize>(result: Result<T, Error>, format: Format) -> ExitCode {
    match result {
        Ok(result) => output::success(&result, format),
        Err(error) => output::failure(&error, format),
    }
}

/// Reports a result whose JSON form holds its warnings.
fn report_with_warnings<T: Display + Serialize>(
    result: Result<T, Error>,
    warnings: impl Fn(&T) -> &[Warning],
    format: Format,
) -> ExitCode {
    if let (Ok(result), Format::Human) = (&result, format) {
        output::warnings(warnings(result));
    }
    report(result, format)
}
