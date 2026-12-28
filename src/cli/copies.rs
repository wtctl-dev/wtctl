use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::task::{JoinError, spawn_blocking};
use wtctl_config::{Pattern, Reach};

use super::config::InForce;
use super::error::Error;
use super::git::{self, MainCheckout, Selection};
use super::output::{self, Warning};
use super::worktreeinclude;
use crate::orchestrator::{self, Copied, Finished, Workshop};

/// Something that a list selects in the main checkout, and that the worktree has now.
#[derive(Debug, Serialize)]
pub(super) struct Copy {
    /// It starts at the root of the worktree.
    path: String,
    /// The same path, also when it is not text.
    #[serde(skip)]
    item: PathBuf,
    action: Action,
    /// What lists it: a namespace, or `.worktreeinclude`.
    from: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Cloned,
    /// At least one file was copied in full.
    Copied,
    Kept,
}

/// What came of copying. It never makes a command fail.
#[derive(Default)]
pub(super) struct Copies {
    /// They are sorted by path.
    pub(super) made: Vec<Copy>,
    pub(super) warnings: Vec<Warning>,
}

/// Why it cannot be told what to copy.
#[derive(Debug, thiserror::Error)]
enum CannotCopy {
    #[error("the repository has no main checkout to copy from")]
    NoMainCheckout,
    #[error("cannot use the folder `.wtctl/local` of the worktree: {0}")]
    Folder(#[from] io::Error),
    #[error(transparent)]
    Git(#[from] Error),
    #[error(transparent)]
    CutShort(#[from] JoinError),
}

/// The patterns of one source. Those of another one take nothing back from what it selects.
struct List<'a> {
    /// The namespace that has it, or `.worktreeinclude`.
    name: &'a str,
    /// The folder in which the patterns start. Its path starts at the root of the worktree.
    folder: &'a str,
    patterns: &'a [Pattern],
}

/// Copies what the namespaces and `.worktreeinclude` select and the worktree does not have.
pub(super) async fn copy(root: &Path, in_force: &InForce) -> Copies {
    match copy_selected(root, in_force).await {
        Ok(copies) => copies,
        Err(reason) => Copies {
            made: Vec::new(),
            warnings: vec![Warning {
                name: "copy".to_owned(),
                message: format!("nothing was copied: {reason}"),
            }],
        },
    }
}

/// Removes what was copied. What the worktree had before stays.
pub(super) async fn remove(root: &Path, copies: Vec<Copy>) {
    let new = copies.into_iter().filter(|copy| !copy.is_kept());
    let items = new.map(|copy| copy.item).collect();
    orchestrator::remove_copies(root.to_owned(), items).await;
}

async fn copy_selected(root: &Path, in_force: &InForce) -> Result<Copies, CannotCopy> {
    // This also removes what an earlier run has left, whether or not there is a pattern now.
    let worktree = root.to_owned();
    let workshop = spawn_blocking(move || Workshop::open(&worktree)).await?;

    let namespaces = in_force.config.namespaces.iter();
    let mut lists: Vec<_> = namespaces
        .map(|(name, namespace)| List {
            name,
            folder: &namespace.path,
            patterns: &namespace.copy,
        })
        .filter(|list| !list.patterns.is_empty())
        .collect();
    let included = worktreeinclude::read(root, in_force.branch.as_ref()).await;
    if lists.is_empty() && matches!(included, Ok(None)) {
        return Ok(Copies::default());
    }
    let main_checkout = match git::main_checkout(root).await? {
        MainCheckout::Elsewhere(folder) => folder,
        MainCheckout::Here => return Ok(Copies::default()),
        MainCheckout::Missing => return Err(CannotCopy::NoMainCheckout),
    };
    let workshop = workshop?;

    let mut copies = Copies::default();
    match &included {
        Ok(None) => {}
        // It comes first, so that an item which a namespace selects too is from here.
        Ok(Some(patterns)) => lists.insert(
            0,
            List {
                name: worktreeinclude::NAME,
                folder: ".",
                patterns,
            },
        ),
        Err(reason) => copies.warnings.push(Warning {
            name: worktreeinclude::NAME.to_owned(),
            message: format!(
                "nothing that `{}` lists was copied: {reason}",
                worktreeinclude::NAME
            ),
        }),
    }
    let mut sources = BTreeMap::new();
    for list in lists {
        copies
            .warnings
            .extend(list.in_other_repositories(&main_checkout));
        for path in list.selected(&workshop, &main_checkout).await? {
            sources.entry(path).or_insert(list.name);
        }
    }
    let items = sources.keys().cloned().collect();

    let finished = orchestrator::copy(workshop, main_checkout, items, |folder| {
        output::progress(&format!("copying {}", folder.display()));
    });
    for Finished { item, result } in finished.await? {
        let path = item.display().to_string();
        match result {
            Ok(outcome) => copies.made.push(Copy {
                path,
                action: outcome.into(),
                from: sources[&item].to_owned(),
                item,
            }),
            Err(reason) => copies.warnings.push(Warning {
                message: format!("{path} was not copied: {reason}"),
                name: path,
            }),
        }
    }
    // Paths are sorted by their parts, and not as text.
    copies.made.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(copies)
}

impl List<'_> {
    /// Warns about the patterns that select nothing because git does not look into another
    /// repository.
    fn in_other_repositories(&self, main_checkout: &Path) -> impl Iterator<Item = Warning> {
        let folder = main_checkout.join(self.folder);
        let patterns = self.patterns.iter().filter(|p| !p.is_exception());
        patterns.filter_map(move |pattern| {
            let repository = pattern
                .way()
                .find(|w| git::is_repository(&folder.join(w)))?;
            Some(Warning {
                name: "copy".to_owned(),
                message: format!(
                    "`{pattern}`, which {} lists, selects nothing: `{}` is a repository of its \
                     own, and can only be copied as a whole",
                    self.name,
                    repository.display()
                ),
            })
        })
    }

    /// The paths that the patterns select. None of them is inside another one.
    async fn selected(
        &self,
        workshop: &Workshop,
        main_checkout: &Path,
    ) -> Result<Vec<PathBuf>, CannotCopy> {
        let mut all = Vec::new();
        let mut inside = Vec::new();
        let mut folders = Vec::new();
        for pattern in self.patterns {
            let line = pattern.from_root(self.folder);
            match pattern.reach() {
                Reach::All => inside.push(line.clone()),
                Reach::Selected(folder) => folders.push(folder.from_root(self.folder)),
                Reach::None => {}
            }
            all.push(line);
        }
        let write = |name: &str, lines: &[String]| -> io::Result<PathBuf> {
            let file = workshop.place(name);
            fs::write(&file, lines.join("\n"))?;
            Ok(file)
        };
        // Each list costs a walk through the checkout.
        let write_any = |name: &str, lines: &[String]| {
            let any = (!lines.is_empty()).then(|| write(name, lines));
            any.transpose()
        };
        let inside = write_any("patterns-inside", &inside)?;
        let folders = write_any("folders", &folders)?;
        let selection = Selection {
            checkout: main_checkout,
            folder: self.folder,
            patterns: &write("patterns", &all)?,
            patterns_inside: inside.as_deref(),
            folders: folders.as_deref(),
        };
        let paths: BTreeSet<_> = selection.paths().await?.into_iter().collect();
        let is_outermost = |path: &&PathBuf| {
            let mut folders = path.ancestors().skip(1);
            !folders.any(|folder| paths.contains(folder))
        };
        Ok(paths.iter().filter(is_outermost).cloned().collect())
    }
}

impl From<Copied> for Action {
    fn from(copied: Copied) -> Self {
        match copied {
            Copied::Kept => Self::Kept,
            Copied::Cloned => Self::Cloned,
            Copied::InFull => Self::Copied,
        }
    }
}

impl Copy {
    pub(super) fn is_kept(&self) -> bool {
        self.action == Action::Kept
    }
}

impl fmt::Display for Copy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            path,
            item: _,
            action,
            from,
        } = self;
        let path = output::in_one_line(path);
        match action {
            Action::Cloned => write!(f, "cloned {path}, which {from} lists"),
            Action::Copied => write!(f, "copied {path} in full, which {from} lists"),
            Action::Kept => write!(f, "kept {path}, which {from} lists"),
        }
    }
}
