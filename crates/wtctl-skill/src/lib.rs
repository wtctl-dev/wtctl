//! The skill that teaches coding agents to use wtctl: its text, the agents it can be
//! installed for, and its files in the home folder.
//!
//! It is handed the home folder, and knows nothing of the CLI or the server. It does
//! not print.

mod folder;
mod harness;
mod skills;

use std::io;
use std::path::PathBuf;

pub use harness::{Harness, UnknownHarness};
pub use skills::{Action, Change, Place, Skills};

/// The whole skill, as it is installed.
pub const TEXT: &str = include_str!("SKILL.md");

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Nothing was changed.
    #[error(
        "wtctl did not write what is at {}, and leaves it alone; move it away, or leave out the \
         agents that read it; nothing was changed",
        path.display()
    )]
    NotOurs { path: PathBuf },
    #[error("cannot {action} {}: {source}", path.display())]
    Failed {
        /// What could not be done, such as "read".
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    /// A field that is not here, such as `allowed-tools`, is an error.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FrontMatter {
        name: String,
        description: String,
        metadata: Metadata,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "kebab-case")]
    struct Metadata {
        generated_by: String,
    }

    #[test]
    fn the_front_matter_follows_the_standard() {
        let rest = TEXT.strip_prefix("---\n").unwrap();
        let (front_matter, _) = rest.split_once("\n---\n").unwrap();
        let front_matter: FrontMatter = serde_saphyr::from_str(front_matter).unwrap();

        assert_eq!(front_matter.name, "wtctl");
        assert!((1..=1024).contains(&front_matter.description.chars().count()));
        assert_eq!(front_matter.metadata.generated_by, "wtctl");
    }
}
