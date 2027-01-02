use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The version of a release, such as `0.2.0`. That of a pre-release is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Release {
    major: u32,
    minor: u32,
    patch: u32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the version of a release is three numbers with dots between them")]
pub struct NotARelease;

impl Release {
    /// Whether this came after `version`, which can be that of a pre-release, such as
    /// `0.2.0-rc.1`. Nothing is newer than what is no version.
    #[must_use]
    pub fn is_newer_than(self, version: &str) -> bool {
        let (numbers, is_pre_release) = match version.split_once('-') {
            Some((numbers, _)) => (numbers, true),
            None => (version, false),
        };
        numbers
            .parse()
            .is_ok_and(|other| self > other || (is_pre_release && self == other))
    }
}

impl FromStr for Release {
    type Err = NotARelease;

    fn from_str(text: &str) -> Result<Self, NotARelease> {
        let number = |part: &str| {
            // Rust also reads `+1`.
            let is_number = part.bytes().all(|b| b.is_ascii_digit());
            part.parse().ok().filter(|_| is_number).ok_or(NotARelease)
        };
        let parts: Vec<_> = text.split('.').collect();
        let [major, minor, patch] = parts.as_slice() else {
            return Err(NotARelease);
        };
        Ok(Self {
            major: number(major)?,
            minor: number(minor)?,
            patch: number(patch)?,
        })
    }
}

impl TryFrom<String> for Release {
    type Error = NotARelease;

    fn try_from(text: String) -> Result<Self, NotARelease> {
        text.parse()
    }
}

impl From<Release> for String {
    fn from(release: Release) -> Self {
        release.to_string()
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            major,
            minor,
            patch,
        } = self;
        write!(f, "{major}.{minor}.{patch}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_numbers_are_a_release() {
        assert_eq!("10.2.0".parse::<Release>().unwrap().to_string(), "10.2.0");
        for text in [
            "",
            "1.2",
            "1.2.3.4",
            "1..3",
            "1.2.+3",
            "1.2.3-rc.1",
            "1.2.3 run this",
            "v1.2.3",
            "1.2.99999999999",
        ] {
            assert_eq!(text.parse::<Release>(), Err(NotARelease), "{text}");
        }
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        let release: Release = "0.10.0".parse().unwrap();
        for older in ["0.9.9", "0.10.0-rc.1", "0.2.0"] {
            assert!(release.is_newer_than(older), "{older}");
        }
        for other in ["0.10.0", "0.10.1", "1.0.0", "0.10.1-rc.1", "unknown"] {
            assert!(!release.is_newer_than(other), "{other}");
        }
    }
}
