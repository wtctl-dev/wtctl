use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use wtctl_config::UserSettings;
use wtctl_model::Release;
use wtctl_platform::{Directories, write_private_file};

const DAY: u64 = 24 * 60 * 60;

/// The newest release of wtctl, as GitHub has told it to the server.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct NewestRelease {
    pub(crate) version: Release,
    /// When GitHub answered, in seconds since 1970.
    asked_at: u64,
}

impl NewestRelease {
    pub(crate) fn told_now(version: Release) -> Self {
        Self {
            version,
            asked_at: now(),
        }
    }

    /// What is known. A file that cannot be used counts as none, because the server writes it
    /// again.
    pub(crate) fn read(directories: &Directories) -> Option<Self> {
        let text = std::fs::read(directories.newest_release()).ok()?;
        serde_json::from_slice(&text).ok()
    }

    pub(crate) fn write(&self, directories: &Directories) -> io::Result<()> {
        write_private_file(&directories.newest_release(), &serde_json::to_vec(self)?)
    }

    pub(crate) fn forget(directories: &Directories) -> io::Result<()> {
        match std::fs::remove_file(directories.newest_release()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Whether it was asked for less than a day ago.
    pub(crate) fn is_recent(&self) -> bool {
        self.is_recent_at(now())
    }

    fn is_recent_at(&self, now: u64) -> bool {
        // A time that is still to come is from a clock that was wrong.
        now.checked_sub(self.asked_at).is_some_and(|ago| ago < DAY)
    }
}

/// Whether wtctl may look for a newer version and tell of it. When the settings cannot be used,
/// it may not, because they could be what turns this off.
pub(crate) fn is_version_check_on() -> bool {
    wtctl_platform::user_settings()
        .and_then(|file| UserSettings::read(&file).ok())
        .is_some_and(|settings| settings.version_check)
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_counts_for_a_day() {
        let newest = NewestRelease {
            version: "0.2.0".parse().unwrap(),
            asked_at: 10 * DAY,
        };
        assert!(newest.is_recent_at(10 * DAY));
        assert!(newest.is_recent_at(11 * DAY - 1));
        assert!(!newest.is_recent_at(11 * DAY));
        assert!(!newest.is_recent_at(10 * DAY - 1));
    }
}
