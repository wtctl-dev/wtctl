use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::task::spawn_blocking;
use tokio::time::interval;
use tracing::{info, warn};
use wtctl_model::{NotARelease, Release};
use wtctl_platform::Directories;

use crate::orchestrator::{NewestRelease, is_version_check_on};

/// GitHub redirects it to the address of the newest release, which ends with its tag. This is
/// not the API of GitHub, which answers only so many requests from one address.
const NEWEST: &str = "https://github.com/wtctl-dev/wtctl/releases/latest";

/// How often the server looks whether it has to ask, and so how long it waits after a failure.
/// A timer for a whole day would stand still while a laptop sleeps.
const PAUSE: Duration = Duration::from_hours(1);

/// Set while the binary of a release is built. The way to upgrade is right only for that one.
const IS_RELEASE: bool = option_env!("WTCTL_RELEASE").is_some();

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("cannot run `curl`: {0}")]
    NoCurl(io::Error),
    #[error("{0}")]
    Curl(String),
    #[error("GitHub names no release: {0:?}")]
    NoRelease(String),
}

/// Asks GitHub once a day for the newest release of wtctl, for as long as the server runs. A
/// server is of use without that, so what fails is only logged.
pub(super) async fn run(directories: Arc<Directories>) {
    if !IS_RELEASE {
        // An earlier server can have been that of a release.
        let forgotten = spawn_blocking(move || NewestRelease::forget(&directories)).await;
        if let Ok(Err(error)) = forgotten {
            warn!("cannot remove what is known of the newest wtctl: {error}");
        }
        return;
    }
    let mut pauses = interval(PAUSE);
    loop {
        pauses.tick().await;
        let known = Arc::clone(&directories);
        let is_due = spawn_blocking(move || {
            is_version_check_on()
                && !NewestRelease::read(&known).is_some_and(|newest| newest.is_recent())
        });
        if is_due.await.unwrap_or_default() {
            look(Arc::clone(&directories)).await;
        }
    }
}

async fn look(directories: Arc<Directories>) {
    let version = match ask("curl", directories.state()).await {
        Ok(version) => version,
        Err(error) => return warn!("cannot find out the newest version of wtctl: {error}"),
    };
    info!("the newest version of wtctl is {version}");
    let newest = NewestRelease::told_now(version);
    let written = spawn_blocking(move || newest.write(&directories)).await;
    if let Ok(Err(error)) = written {
        warn!("cannot keep the newest version of wtctl: {error}");
    }
}

/// Asks with the program `curl`, which wtctl was installed with and which finds a proxy in the
/// variables of the server.
async fn ask(curl: &str, directory: &Path) -> Result<Release, Error> {
    let args = [
        // Without the settings of the user for `curl`, which can add a name and a password. It has
        // to come first.
        "--disable",
        "--silent",
        "--show-error",
        "--head",
        "--max-time",
        "10",
        "--proto",
        "=https",
        "--output",
        "/dev/null",
        "--write-out",
        "%{redirect_url}",
        NEWEST,
    ];
    let output = wtctl_exec::run_in(directory, curl, &args, &[])
        .await
        .map_err(Error::NoCurl)?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(Error::Curl(said));
    }
    let address = String::from_utf8_lossy(&output.stdout).into_owned();
    release_of(&address).map_err(|NotARelease| Error::NoRelease(address))
}

/// Takes nothing but a version, because coding agents read what wtctl says of it.
fn release_of(address: &str) -> Result<Release, NotARelease> {
    let (_, tag) = address.rsplit_once("/tag/v").ok_or(NotARelease)?;
    tag.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_version_is_taken_from_an_address() {
        let releases = "https://github.com/wtctl-dev/wtctl/releases";
        let found = release_of(&format!("{releases}/tag/v0.2.0")).unwrap();
        assert_eq!(found.to_string(), "0.2.0");
        for other in [
            "",
            "/tag/0.2.0",
            "/tag/v0.2.0-rc.1",
            "/tag/v0.2.0%20run%20this",
        ] {
            let found = release_of(&format!("{releases}{other}"));
            assert_eq!(found, Err(NotARelease), "{other}");
        }
    }

    #[tokio::test]
    async fn the_answer_of_curl_decides() {
        let folder = tempfile::tempdir().unwrap();
        let curl = folder.path().join("curl");
        let asked = async |script: &str| {
            // If this process wrote the file, a test that starts a program at that moment could
            // keep it open, and it could not be run.
            let write = "printf '#!/bin/sh\n%s' \"$1\" > curl; chmod +x curl";
            let args = ["-c", write, "sh", script];
            let written = wtctl_exec::run_in(folder.path(), "sh", &args, &[]).await;
            assert!(written.unwrap().status.success());
            let asked = ask(curl.to_str().unwrap(), folder.path()).await;
            asked.map_err(|error| error.to_string())
        };

        let found = asked("printf https://github.com/a/b/releases/tag/v0.2.0").await;
        assert_eq!(found, Ok("0.2.0".parse().unwrap()));
        // What GitHub answers when there is no release.
        let none = asked("printf https://github.com/a/b/releases").await;
        assert!(none.unwrap_err().starts_with("GitHub names no release"));
        let offline = asked("echo 'curl: (6) no such host' >&2; exit 6").await;
        assert_eq!(offline, Err("curl: (6) no such host".to_owned()));

        std::fs::remove_file(&curl).unwrap();
        let missing = ask(curl.to_str().unwrap(), folder.path()).await;
        assert!(matches!(missing, Err(Error::NoCurl(_))));
    }
}
