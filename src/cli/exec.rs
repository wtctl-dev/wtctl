use std::ffi::OsString;

use super::error::Error;
use super::{env, output};

/// Runs the first word of `command` with the others as its arguments. Returns
/// only when the program was not started.
pub(super) async fn exec(namespace: Option<String>, command: Vec<OsString>) -> Error {
    let mut words = command.into_iter();
    // The command line is not accepted without a program.
    let program = words.next().unwrap_or_default();
    replace(namespace, program, &words.collect::<Vec<_>>()).await
}

/// Runs the user's shell. Returns only when it was not started.
pub(super) async fn shell(namespace: Option<String>) -> Error {
    let shell = std::env::var_os("SHELL").filter(|shell| !shell.is_empty());
    let shell = shell.unwrap_or_else(|| "/bin/sh".into());
    replace(namespace, shell, &[]).await
}

async fn replace(namespace: Option<String>, program: OsString, args: &[OsString]) -> Error {
    match env::env(namespace).await {
        Ok(env) => {
            // Once the program runs, nothing else can print them.
            output::warnings(env.warnings());
            let source = wtctl_exec::replace_with(&program, args, env.variables());
            Error::ExecFailed { program, source }
        }
        Err(error) => error,
    }
}
