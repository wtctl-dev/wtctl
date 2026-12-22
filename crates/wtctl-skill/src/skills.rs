use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::folder::{Content, Folder};
use crate::{Error, Harness};

/// The skill in the home folder, wherever an agent looks for it.
///
/// What is in the folders is the only record of the agents it is installed for.
#[derive(Debug)]
pub struct Skills {
    places: Vec<Place>,
}

/// One place for the skill, and every agent that finds it there.
#[derive(Debug)]
pub struct Place {
    skills: &'static str,
    /// The same folder without links, which tells whether two places are one.
    leads_to: PathBuf,
    folder: Folder,
    harnesses: Vec<&'static Harness>,
}

/// What was done about the skill in one place.
#[derive(Debug)]
pub struct Change {
    /// The file of the skill.
    pub path: PathBuf,
    pub harnesses: Vec<&'static Harness>,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Installed,
    Updated,
    /// It is installed, and was up to date.
    Unchanged,
    Removed,
    /// It was to be removed, and was not there.
    NotInstalled,
}

/// What becomes of the skill where it is installed and was not chosen.
#[derive(Debug, Clone, Copy)]
enum Others {
    Refresh,
    Remove,
}

impl Action {
    /// What brings an installed skill up to date. Where wtctl has installed none, that is
    /// nothing.
    fn to_refresh(content: Content) -> Option<Self> {
        match content {
            Content::Nothing | Content::NotOurs => None,
            Content::Current => Some(Self::Unchanged),
            Content::OutOfDate => Some(Self::Updated),
        }
    }
}

impl Skills {
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        let mut places: Vec<Place> = Vec::new();
        for harness in Harness::all() {
            let skills = home.join(harness.skills);
            // One that does not exist yet leads nowhere else.
            let leads_to = skills.canonicalize().unwrap_or_else(|_| skills.clone());
            match places.iter_mut().find(|p| p.leads_to == leads_to) {
                Some(place) => place.harnesses.push(harness),
                None => places.push(Place {
                    skills: harness.skills,
                    leads_to,
                    folder: Folder::new(&skills),
                    harnesses: vec![harness],
                }),
            }
        }
        Self { places }
    }

    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// Installs the skill for these agents, and brings every other copy up to date.
    pub fn install(&self, harnesses: &[&Harness]) -> Result<Vec<Result<Change, Error>>, Error> {
        self.install_with(harnesses, Others::Refresh)
    }

    /// Installs the skill for these agents, and removes every other copy.
    pub fn install_only(
        &self,
        harnesses: &[&Harness],
    ) -> Result<Vec<Result<Change, Error>>, Error> {
        self.install_with(harnesses, Others::Remove)
    }

    fn install_with(
        &self,
        harnesses: &[&Harness],
        others: Others,
    ) -> Result<Vec<Result<Change, Error>>, Error> {
        carry_out(&self.places, |place, content| {
            if place.is_read_by(harnesses) {
                return match content {
                    Content::Nothing => Ok(Some(Action::Installed)),
                    Content::Current => Ok(Some(Action::Unchanged)),
                    Content::OutOfDate => Ok(Some(Action::Updated)),
                    Content::NotOurs => Err(place.not_ours()),
                };
            }
            let refresh = Action::to_refresh(content);
            Ok(match others {
                Others::Refresh => refresh,
                Others::Remove => refresh.map(|_| Action::Removed),
            })
        })
    }

    /// Brings every installed copy up to date, and installs none. One that fails does not
    /// keep it from the others.
    #[must_use]
    pub fn refresh(&self) -> Vec<Result<Change, Error>> {
        let results = self.places.iter().map(Place::refresh);
        results.filter_map(Result::transpose).collect()
    }

    /// Removes the skill from every place where one of these agents finds it.
    pub fn remove(&self, harnesses: &[&Harness]) -> Result<Vec<Result<Change, Error>>, Error> {
        let places = self.places.iter().filter(|p| p.is_read_by(harnesses));
        carry_out(places, |place, content| match content {
            Content::Nothing => Ok(Some(Action::NotInstalled)),
            Content::Current | Content::OutOfDate => Ok(Some(Action::Removed)),
            Content::NotOurs => Err(place.not_ours()),
        })
    }

    /// Removes every skill that wtctl wrote.
    pub fn remove_all(&self) -> Result<Vec<Result<Change, Error>>, Error> {
        carry_out(&self.places, |_, content| {
            Ok(match content {
                Content::Nothing => Some(Action::NotInstalled),
                Content::Current | Content::OutOfDate => Some(Action::Removed),
                Content::NotOurs => None,
            })
        })
    }
}

/// Decides for each place what to do, and then does it.
///
/// An error of `decide` refuses the whole command. It comes before the first change, so
/// that nothing was changed. A place that cannot be read or changed is a failure of its
/// own, and does not keep the skill from the others.
fn carry_out<'a>(
    places: impl IntoIterator<Item = &'a Place>,
    decide: impl Fn(&Place, Content) -> Result<Option<Action>, Error>,
) -> Result<Vec<Result<Change, Error>>, Error> {
    let mut steps = Vec::new();
    for place in places {
        let action = match place.folder.content() {
            Ok(content) => decide(place, content)?.map(Ok),
            Err(error) => Some(Err(error)),
        };
        steps.extend(action.map(|action| (place, action)));
    }
    steps.sort_by_key(|(place, _)| place.folder.file());
    let results = steps.into_iter();
    Ok(results
        .map(|(place, action)| place.carry_out(action?))
        .collect())
}

impl Place {
    /// Where the agents look for skills, in the home folder.
    #[must_use]
    pub fn skills(&self) -> &str {
        self.skills
    }

    #[must_use]
    pub fn harnesses(&self) -> &[&'static Harness] {
        &self.harnesses
    }

    /// Whether a skill that wtctl wrote is there.
    pub fn is_installed(&self) -> Result<bool, Error> {
        Ok(match self.folder.content()? {
            Content::Current | Content::OutOfDate => true,
            Content::Nothing | Content::NotOurs => false,
        })
    }

    fn refresh(&self) -> Result<Option<Change>, Error> {
        let action = Action::to_refresh(self.folder.content()?);
        action.map(|action| self.carry_out(action)).transpose()
    }

    fn is_read_by(&self, harnesses: &[&Harness]) -> bool {
        self.harnesses.iter().any(|own| harnesses.contains(own))
    }

    fn carry_out(&self, action: Action) -> Result<Change, Error> {
        match action {
            Action::Installed | Action::Updated => self.folder.write()?,
            Action::Removed => self.folder.remove()?,
            Action::Unchanged | Action::NotInstalled => {}
        }
        Ok(Change {
            path: self.folder.file().to_owned(),
            harnesses: self.harnesses.clone(),
            action,
        })
    }

    fn not_ours(&self) -> Error {
        Error::NotOurs {
            path: self.folder.path().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    use tempfile::TempDir;

    use super::*;
    use crate::TEXT;

    /// Whoever adds an agent need not know that others read the same folder.
    #[test]
    fn agents_that_share_a_folder_have_one_place() {
        let skills = Skills::in_home(Path::new("/home/ada"));
        let folders: Vec<_> = skills.places().iter().map(Place::skills).collect();
        assert_eq!(
            folders,
            [
                ".claude/skills",
                ".agents/skills",
                ".cline/skills",
                ".kiro/skills"
            ]
        );
        let placed: usize = skills.places().iter().map(|p| p.harnesses().len()).sum();
        assert_eq!(placed, Harness::all().len());
    }
    #[test]
    fn a_refresh_changes_only_old_skills_and_survives_a_failure() {
        const OLD: &str = "---\nmetadata:\n  generated-by: wtctl\n---\n";
        const NOT_OURS: &str = "mine";
        let home = TempDir::new().unwrap();
        let folder = |agent: &str| home.path().join(agent).join("skills/wtctl");
        // There is none for Kiro.
        for (agent, text) in [(".claude", OLD), (".agents", OLD), (".cline", NOT_OURS)] {
            fs::create_dir_all(folder(agent)).unwrap();
            fs::write(folder(agent).join("SKILL.md"), text).unwrap();
        }
        let set_mode = |mode| {
            fs::set_permissions(folder(".claude"), Permissions::from_mode(mode)).unwrap();
        };
        let text = |agent| fs::read_to_string(folder(agent).join("SKILL.md")).unwrap();
        let skills = Skills::in_home(home.path());

        set_mode(0o500);
        let results = skills.refresh();
        set_mode(0o700);
        let [Err(error), Ok(change)] = results.as_slice() else {
            panic!("{results:?}");
        };
        let failed = folder(".claude").join("SKILL.md");
        assert!(error.to_string().contains(failed.to_str().unwrap()));
        assert_eq!(change.action, Action::Updated);
        assert_eq!(text(".claude"), OLD);
        assert_eq!(text(".agents"), TEXT);
        assert_eq!(text(".cline"), NOT_OURS);
        assert!(!home.path().join(".kiro").exists());

        let actions: Vec<_> = skills
            .refresh()
            .into_iter()
            .map(|r| r.unwrap().action)
            .collect();
        assert_eq!(actions, [Action::Updated, Action::Unchanged]);
    }
}
