use std::fmt;

use serde::{Deserialize, Serialize};

use super::psql::{Login, Script};
use crate::Failure;

/// The database that every server has.
pub(super) const MAINTENANCE: &str = "postgres";

/// The oldest version that can end the connections to a database that it drops.
const OLDEST: u32 = 13;

/// A server as `psql` reached it, so that it is found again from any other shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Server {
    /// The folder of the socket, when it was reached through one.
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) user: String,
}

impl Server {
    /// Finds out where the login leads, and fails when databases cannot be made there.
    pub(super) async fn reach(mut login: Login<'_>) -> Result<Self, Failure> {
        // `psql` goes to this address, and would tell only the host that belongs to it.
        let address = std::env::var("PGHOSTADDR").ok();
        if login.host.is_none_or(str::is_empty) {
            login.host = address.as_deref();
        }
        let script = Script {
            text: "\\echo :HOST\n\\echo :PORT\n\\echo :USER\n\
                   SELECT current_setting('server_version_num');\n\
                   SELECT current_setting('is_superuser');\n"
                .to_owned(),
            secret: None,
        };
        let printed = login.run(MAINTENANCE, &script).await?.output;
        let not_understood = || {
            Failure::new(format!(
                "`psql` gave an answer that nobody expects: {printed:?}"
            ))
        };
        let lines: Vec<_> = printed.lines().collect();
        let [host, port, user, version, is_superuser] = lines[..] else {
            return Err(not_understood());
        };
        let server = Self {
            host: host.to_owned(),
            port: port.parse().map_err(|_| not_understood())?,
            user: user.to_owned(),
        };
        // 130004 is version 13.4.
        let version = version.parse::<u32>().map_err(|_| not_understood())? / 10_000;
        if version < OLDEST {
            return Err(Failure::new(format!(
                "the server {server} has version {version} of Postgres, and wtctl needs \
                 {OLDEST} or newer"
            )));
        }
        if is_superuser != "on" {
            return Err(Failure::new(format!(
                "the user `{user}` is not a superuser on the server {server}"
            )));
        }
        Ok(server)
    }

    pub(super) fn login<'a>(&'a self, password: Option<&'a str>) -> Login<'a> {
        Login {
            host: Some(&self.host),
            port: Some(self.port),
            user: Some(&self.user),
            password,
        }
    }

    /// The host for an app. Many drivers cannot use a socket, and a role with a password is
    /// often not let in there.
    pub(super) fn host_for_apps(&self) -> &str {
        // The second is a socket without a file, which only Linux has.
        if self.host.starts_with(['/', '@']) {
            "localhost"
        } else {
            &self.host
        }
    }

    /// The address for an app, as in a URL.
    pub(super) fn address_for_apps(&self) -> String {
        address(self.host_for_apps(), self.port)
    }
}

impl fmt::Display for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&address(&self.host, self.port))
    }
}

fn address(host: &str, port: u16) -> String {
    if host.contains(':') {
        // An IPv6 address can end in `%` and the name of a network card.
        format!("[{}]:{port}", host.replace('%', "%25"))
    } else {
        format!("{host}:{port}")
    }
}
