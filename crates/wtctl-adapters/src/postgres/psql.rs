use std::io;
use std::process::Output;

use crate::Failure;

/// How `psql` gets to a server. Whatever is missing, it finds as it does for the developer.
#[derive(Debug, Clone, Copy)]
pub(super) struct Login<'a> {
    pub(super) host: Option<&'a str>,
    pub(super) port: Option<u16>,
    pub(super) user: Option<&'a str>,
    pub(super) password: Option<&'a str>,
}

/// What `psql` is to do.
pub(super) struct Script {
    pub(super) text: String,
    /// A password in it, which no message may repeat.
    pub(super) secret: Option<String>,
}

/// What `psql` printed when it succeeded.
pub(super) struct Printed {
    pub(super) output: String,
    /// What it said on standard error, in one line.
    pub(super) said: String,
}

impl Login<'_> {
    /// Runs the script in a database, and stops at the first statement that fails.
    pub(super) async fn run(&self, database: &str, script: &Script) -> Result<Printed, Failure> {
        let port = self.port.map(|port| port.to_string());
        let database = if self.host.is_some_and(|host| !host.is_empty()) {
            // An address from the shell or from a service would count more than the host.
            // An empty one leaves both out.
            &format!("dbname='{database}' hostaddr=''")
        } else {
            database
        };
        // It reads no `.psqlrc`, asks for no password, and prints nothing but the results.
        let mut args = vec![
            "-X",
            "-w",
            "-q",
            "-At",
            "-v",
            "ON_ERROR_STOP=1",
            "-d",
            database,
        ];
        for (option, value) in [
            ("-h", self.host),
            ("-p", port.as_deref()),
            ("-U", self.user),
        ] {
            if let Some(value) = value {
                args.extend([option, value]);
            }
        }

        let mut variables = Vec::new();
        if std::env::var_os("PGCONNECT_TIMEOUT").is_none() {
            variables.push(("PGCONNECT_TIMEOUT", Some("10")));
        }
        if let Some(password) = self.password {
            variables.push(("PGPASSWORD", Some(password)));
            if self.host.is_some() && self.port.is_some() && self.user.is_some() {
                // A service has nothing to add, and its password would count more.
                variables.push(("PGSERVICE", None));
            }
        }

        let output = wtctl_exec::run_with_input("psql", &args, &variables, &script.text);
        let Output {
            status,
            stdout,
            stderr,
        } = output.await.map_err(|error| not_run(&error))?;
        let said = in_one_line(&String::from_utf8_lossy(&stderr));
        let said = match &script.secret {
            Some(secret) => said.replace(secret, "[password]"),
            None => said,
        };
        if status.success() {
            let output = String::from_utf8_lossy(&stdout).into_owned();
            Ok(Printed { output, said })
        } else if said.is_empty() {
            Err(Failure::new(format!("`psql` ended with {status}")))
        } else {
            Err(Failure::new(format!("`psql` failed: {said}")))
        }
    }
}

/// Fails when there is no `psql`. It contacts no server.
pub(super) async fn require() -> Result<(), Failure> {
    let ran = wtctl_exec::run_with_input("psql", &["--version"], &[], "").await;
    ran.map(drop).map_err(|error| not_run(&error))
}

fn not_run(error: &io::Error) -> Failure {
    if error.kind() == io::ErrorKind::NotFound {
        Failure::new("there is no `psql` on the `PATH`; install the client programs of Postgres")
    } else {
        Failure::new(format!("`psql` cannot be run: {error}"))
    }
}

fn in_one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let lines: Vec<_> = lines
        .map(|line| line.strip_prefix("psql: error: ").unwrap_or(line))
        .collect();
    lines.join(" ")
}
