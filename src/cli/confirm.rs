//! Asks a person before something is destroyed.

use std::fmt;
use std::io::{self, BufRead, IsTerminal};
use std::path::PathBuf;

use tokio::task::block_in_place;
use wtctl_model::{ListedResource, VaultName};

use super::error::Error;
use super::pool::Unfinished;
use super::table::table;
use super::{client, output};

/// An environment that is to be removed, and what goes with it.
pub(super) struct Loss {
    environment: String,
    place: Place,
    resources: Vec<ListedResource>,
    /// The values that the vault has only for this environment.
    vault_values: Vec<VaultName>,
}

/// Where the worktree of an environment is.
pub(super) enum Place {
    Worktree {
        path: PathBuf,
        /// What keeps the next lease from getting the worktree, if it belongs to the pool.
        unfinished: Option<Unfinished>,
    },
    /// The worktree may have been moved or deleted since.
    LastKnown(Option<String>),
}

impl Loss {
    pub(super) async fn of(environment: String, place: Place) -> Result<Self, Error> {
        Ok(Self {
            resources: client::resources(environment.clone()).await?,
            vault_values: client::environment_vault_names(environment.clone()).await?,
            environment,
            place,
        })
    }
}

/// Asks on the terminal whether all of this may be removed, and fails unless the answer is
/// yes. Call it after every check that can fail, and before the first change. The answer can
/// take long, so check again afterwards what another command can have changed.
pub(super) fn confirm(losses: &[Loss]) -> Result<(), Error> {
    let list = |begin: &str| {
        let losses = losses.iter().map(|loss| format!("{begin} {loss}\n"));
        losses.collect::<String>()
    };
    if !can_ask() {
        return Err(Error::NoTerminal(format!(
            "there is no terminal to ask on; add `--yes` to go on without a question\n{}",
            list("This would remove").trim_end()
        )));
    }

    let whose = if losses.len() == 1 { "Its" } else { "Their" };
    let question = format!(
        "{}{whose} data cannot be brought back. Go on? [y/N] ",
        list("This removes")
    );
    let answer = wtctl_platform::discard_typed_ahead()
        .and_then(|()| output::question(&question))
        .and_then(|()| block_in_place(|| is_yes(&mut io::stdin().lock())));
    match answer {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::NotConfirmed(
            "nothing was removed, because the answer was not yes",
        )),
        Err(error) => Err(Error::NoTerminal(format!(
            "cannot ask on the terminal: {error}"
        ))),
    }
}

/// Whether there is somebody to ask. With one of the two in a file, the question would be there,
/// and the command would seem to hang.
pub(super) fn can_ask() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

/// Reads one line, and returns whether it is a yes.
fn is_yes(input: &mut impl BufRead) -> io::Result<bool> {
    let mut line = Vec::new();
    input.read_until(b'\n', &mut line)?;
    let answer = line.trim_ascii();
    Ok(answer.eq_ignore_ascii_case(b"y") || answer.eq_ignore_ascii_case(b"yes"))
}

impl fmt::Display for Loss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "environment {}", self.environment)?;
        match &self.place {
            Place::Worktree { path, .. } => write!(f, " of {}", path.display())?,
            Place::LastKnown(Some(path)) => write!(f, ", last known path {path}")?,
            Place::LastKnown(None) => {}
        }

        let resources = self.resources.iter().map(|resource| {
            let record = &resource.record;
            [String::new(), record.name.to_string(), record.kind.clone()]
        });
        let vault_values = self.vault_values.iter().map(|name| {
            let what = "value of the vault for this environment";
            [String::new(), name.to_string(), what.to_owned()]
        });
        let rows: Vec<_> = resources.chain(vault_values).collect();
        if !rows.is_empty() {
            write!(f, ", with:\n{}", table(&rows))?;
        }
        if let Place::Worktree {
            path,
            unfinished: Some(unfinished),
        } = &self.place
        {
            write!(f, "\n{}", unfinished.advice(path))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_y_and_yes_are_a_yes() {
        for (typed, expected) in [
            ("y\n", true),
            ("YES\r\n", true),
            (" yes \n", true),
            ("\n", false),
            ("n\n", false),
            ("yes please\n", false),
            // The end of the input.
            ("", false),
            // Only the first line is the answer.
            ("n\ny\n", false),
        ] {
            assert_eq!(
                is_yes(&mut typed.as_bytes()).unwrap(),
                expected,
                "{typed:?}"
            );
        }
    }
}
