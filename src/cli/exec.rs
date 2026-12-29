use std::ffi::OsString;

use super::args::Target;
use super::error::Error;
use super::{env, output};

/// Runs the first word of `command` with the others as its arguments. Returns
/// only when the program was not started.
pub(super) async fn exec(target: Target, command: Vec<OsString>) -> Error {
    let mut words = command.into_iter();
    // The command line is not accepted without a program.
    let program = words.next().unwrap_or_default();
    replace(target, program, &words.collect::<Vec<_>>()).await
}

/// Runs the user's shell. Returns only when it was not started.
pub(super) async fn shell(target: Target) -> Error {
    let shell = std::env::var_os("SHELL").filter(|shell| !shell.is_empty());
    let shell = shell.unwrap_or_else(|| "/bin/sh".into());
    replace(target, shell, &[]).await
}

async fn replace(target: Target, program: OsString, args: &[OsString]) -> Error {
    match env::env_and_worktree(target).await {
        Ok((env, about)) => {
            // Once the program runs, nothing else can print them.
            output::warnings(env.warnings());
            let source = wtctl_exec::replace_with(&program, args, env.for_program(&about));
            Error::ExecFailed { program, source }
        }
        Err(error) => error,
    }
}
