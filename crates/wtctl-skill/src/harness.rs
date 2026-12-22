use std::path::Path;
use std::str::FromStr;

/// A coding agent that reads skills from a folder in the home folder.
#[derive(Debug, PartialEq, Eq)]
pub struct Harness {
    /// The name that stands for it on a command line.
    pub name: &'static str,
    /// The name for people.
    pub label: &'static str,
    /// Where it looks for skills, in the home folder.
    pub(crate) skills: &'static str,
    /// The folder in the home folder that shows that it is on the machine.
    found_by: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("wtctl knows no such agent")]
pub struct UnknownHarness;

/// To support another agent, add it here. Nothing else names one.
const HARNESSES: &[Harness] = &[
    Harness {
        name: "claude",
        label: "Claude Code",
        skills: ".claude/skills",
        found_by: Some(".claude"),
    },
    Harness {
        name: "amp",
        label: "Amp",
        skills: SHARED,
        found_by: Some(".config/amp"),
    },
    Harness {
        name: "antigravity",
        label: "Antigravity",
        skills: SHARED,
        found_by: Some(".gemini"),
    },
    Harness {
        name: "codex",
        label: "Codex",
        skills: SHARED,
        found_by: Some(".codex"),
    },
    Harness {
        name: "devin",
        label: "Devin CLI",
        skills: SHARED,
        found_by: Some(".config/devin"),
    },
    Harness {
        name: "gemini",
        label: "Gemini CLI",
        skills: SHARED,
        found_by: Some(".gemini"),
    },
    Harness {
        name: "copilot",
        label: "GitHub Copilot",
        skills: SHARED,
        found_by: Some(".copilot"),
    },
    Harness {
        name: "goose",
        label: "Goose",
        skills: SHARED,
        found_by: Some(".config/goose"),
    },
    Harness {
        name: "opencode",
        label: "OpenCode",
        skills: SHARED,
        found_by: Some(".config/opencode"),
    },
    Harness {
        name: "warp",
        label: "Warp",
        skills: SHARED,
        found_by: Some(".warp"),
    },
    Harness {
        name: "zed",
        label: "Zed",
        skills: SHARED,
        found_by: Some(".config/zed"),
    },
    Harness {
        name: "other",
        label: "any other agent that reads this folder",
        skills: SHARED,
        found_by: None,
    },
    Harness {
        name: "cline",
        label: "Cline",
        skills: ".cline/skills",
        found_by: Some(".cline"),
    },
    Harness {
        name: "kiro",
        label: "Kiro",
        skills: ".kiro/skills",
        found_by: Some(".kiro"),
    },
];

/// The folder that agents of different makers have agreed on.
const SHARED: &str = ".agents/skills";

impl Harness {
    #[must_use]
    pub fn all() -> &'static [Self] {
        HARNESSES
    }

    /// Whether it seems to be on the machine. This is only a hint.
    #[must_use]
    pub fn is_found(&self, home: &Path) -> bool {
        self.found_by
            .is_some_and(|folder| home.join(folder).is_dir())
    }
}

impl FromStr for &'static Harness {
    type Err = UnknownHarness;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let mut all = Harness::all().iter();
        all.find(|harness| harness.name == name)
            .ok_or(UnknownHarness)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn no_two_have_the_same_name() {
        let names: HashSet<_> = Harness::all().iter().map(|harness| harness.name).collect();
        assert_eq!(names.len(), Harness::all().len());
    }
}
