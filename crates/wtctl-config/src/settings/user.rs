use std::fs;
use std::io;
use std::num::NonZeroUsize;
use std::path::Path;

use serde::de::MapAccess;

use super::report::Report;
use super::section::{Section, boolean, parse, section, text, unknown};
use crate::Problem;

/// The user's own settings. One that the file does not hold has its default.
#[derive(Debug, PartialEq, Eq)]
pub struct UserSettings {
    pub pool: PoolSettings,
    /// Whether wtctl looks for a newer version of itself.
    pub version_check: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct PoolSettings {
    /// How many worktrees a pool may have. Without it, there is no maximum.
    pub max_size: Option<NonZeroUsize>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            pool: PoolSettings::default(),
            version_check: true,
        }
    }
}

impl UserSettings {
    /// Reads the file, which does not have to be there. An error holds at least one problem.
    pub fn read(file: &Path) -> Result<Self, Vec<Problem>> {
        let name = file.display().to_string();
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            // A link that leads nowhere is a mistake, and not a file that nobody has written.
            Err(error) if error.kind() == io::ErrorKind::NotFound && !leads_nowhere(file) => {
                return Ok(Self::default());
            }
            Err(error) => {
                let message = format!("cannot read it: {error}");
                return Err(vec![Report::new(&name).at(None, message)]);
            }
        };
        let (settings, mut report) = parse::<Self>(&name, &text);
        report.problems.append(&mut report.unknown);
        match settings {
            Some(settings) if report.problems.is_empty() => Ok(settings),
            _ => Err(report.problems),
        }
    }
}

/// Whether the file, or a folder that it is in, is a link to something that is not there.
fn leads_nowhere(file: &Path) -> bool {
    let mut paths = file.ancestors();
    paths.any(|path| path.is_symlink() && !path.exists())
}

impl Section for UserSettings {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "pool" => self.pool = section(PoolSettings::default(), values, report)?,
            "version_check" => {
                // After a mistake, nobody gets these settings.
                self.version_check = boolean(line, values, report)?.unwrap_or_default();
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

impl Section for PoolSettings {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "max_size" => {
                let written = text(values, report)?.unwrap_or_default();
                self.max_size = written.parse().ok();
                if self.max_size.is_none() {
                    report.broken(line, "it must be a whole number from 1");
                }
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn read(text: &str) -> Result<UserSettings, Vec<Problem>> {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.yaml");
        fs::write(&file, text).unwrap();
        UserSettings::read(&file)
    }

    #[test]
    fn a_setting_that_is_not_there_has_its_default() {
        for text in ["", "# pool:\n", "pool:\n"] {
            assert_eq!(read(text), Ok(UserSettings::default()), "{text}");
        }
        let settings = read("pool:\n  max_size: 5\n").unwrap();
        assert_eq!(settings.pool.max_size, NonZeroUsize::new(5));
        assert!(settings.version_check);
        assert!(!read("version_check: false").unwrap().version_check);
    }

    #[test]
    fn every_mistake_has_its_place() {
        for (text, line, key, words) in [
            ("pool: {}\npol: 1", 2, Some("pol"), "no such setting"),
            (
                "pool:\n  max_sise: 5",
                2,
                Some("pool.max_sise"),
                "no such setting",
            ),
            ("pool:\n  max_size: 0", 2, Some("pool.max_size"), "from 1"),
            ("pool:\n  max_size: 1.5", 2, Some("pool.max_size"), "from 1"),
            ("pool:\n  max_size:", 2, Some("pool.max_size"), "from 1"),
            (
                "pool:\n  max_size: [5]",
                2,
                Some("pool.max_size"),
                "single text",
            ),
            ("version_check: no", 1, Some("version_check"), "`false`"),
            ("pool: 5", 1, Some("pool"), "must hold settings"),
            ("pool: {", 1, None, "not valid YAML"),
        ] {
            let problems = read(text).unwrap_err();
            let [problem] = problems.as_slice() else {
                panic!("{text}: {problems:?}");
            };
            assert_eq!(problem.line, Some(line), "{text}");
            assert_eq!(problem.key.as_deref(), key, "{text}");
            assert!(problem.message.contains(words), "{text}: {problem}");
        }
    }

    #[test]
    fn a_link_that_leads_nowhere_is_a_mistake() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.yaml");
        assert_eq!(UserSettings::read(&file), Ok(UserSettings::default()));

        symlink("dotfiles/settings.yaml", &file).unwrap();
        let linked_folder = folder.path().join("wtctl");
        symlink("dotfiles/wtctl", &linked_folder).unwrap();
        for file in [file, linked_folder.join("settings.yaml")] {
            let problems = UserSettings::read(&file).unwrap_err();
            assert!(problems[0].message.starts_with("cannot read it: "));
        }
    }
}
