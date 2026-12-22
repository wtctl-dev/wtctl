use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::task::{JoinError, spawn_blocking};
use wtctl_config::{Config, Namespace, Pattern, Reach};

use super::error::Error;
use super::git::{self, MainCheckout, Selection};
use super::output::{self, Warning};
use crate::orchestrator::{self, Copied, Finished, Workshop};

/// Something that the config selects in the main checkout, and that the worktree has now.
#[derive(Debug, Serialize)]
pub(super) struct Copy {
    /// It starts at the root of the worktree.
    path: String,
    action: Action,
    /// What lists it, such as a namespace.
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
    #[error("cannot use the folder `.wtctl` of the worktree: {0}")]
    Folder(#[from] io::Error),
    #[error(transparent)]
    Git(#[from] Error),
    #[error(transparent)]
    CutShort(#[from] JoinError),
}

/// Copies what the namespaces select and the worktree does not have.
pub(super) async fn copy(root: &Path, config: &Config) -> Copies {
    match copy_selected(root, config).await {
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

async fn copy_selected(root: &Path, config: &Config) -> Result<Copies, CannotCopy> {
    // This also removes what an earlier run has left, whether or not there is a pattern now.
    let worktree = root.to_owned();
    let workshop = spawn_blocking(move || Workshop::open(&worktree)).await?;

    let lists = config.namespaces.iter();
    let lists: Vec<_> = lists.filter(|(_, n)| !n.copy.is_empty()).collect();
    if lists.is_empty() {
        return Ok(Copies::default());
    }
    let main_checkout = match git::main_checkout().await? {
        MainCheckout::Elsewhere(folder) => folder,
        MainCheckout::Here => return Ok(Copies::default()),
        MainCheckout::Missing => return Err(CannotCopy::NoMainCheckout),
    };
    let workshop = workshop?;

    let mut copies = Copies::default();
    let mut sources = BTreeMap::new();
    for (name, namespace) in lists {
        let folder = main_checkout.join(&namespace.path);
        let patterns = namespace.copy.iter();
        copies
            .warnings
            .extend(patterns.filter_map(|p| in_other_repository(&folder, name, p)));
        for path in selected(&workshop, &main_checkout, namespace).await? {
            sources.entry(path).or_insert(name);
        }
    }
    let items = sources.keys().filter(|path| {
        let mut folders = path.ancestors().skip(1);
        !folders.any(|folder| sources.contains_key(folder))
    });
    let items = items.cloned().collect();

    let finished = orchestrator::copy(workshop, main_checkout, items, |folder| {
        output::progress(&format!("copying {}", folder.display()));
    });
    for Finished { item, result } in finished.await? {
        let path = item.display().to_string();
        match result {
            Ok(outcome) => copies.made.push(Copy {
                path,
                action: outcome.into(),
                from: sources[&item].clone(),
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

/// Warns about a pattern that selects nothing because git does not look into another repository.
fn in_other_repository(folder: &Path, namespace: &str, pattern: &Pattern) -> Option<Warning> {
    if pattern.is_exception() {
        return None;
    }
    let repository = pattern
        .way()
        .find(|w| git::is_repository(&folder.join(w)))?;
    Some(Warning {
        name: "copy".to_owned(),
        message: format!(
            "`{pattern}`, which {namespace} lists, selects nothing: `{}` is a repository of its \
             own, and can only be copied as a whole",
            repository.display()
        ),
    })
}

/// The paths that a namespace selects.
async fn selected(
    workshop: &Workshop,
    main_checkout: &Path,
    namespace: &Namespace,
) -> Result<Vec<PathBuf>, CannotCopy> {
    let mut all = Vec::new();
    let mut inside = Vec::new();
    let mut folders = Vec::new();
    for pattern in &namespace.copy {
        let line = pattern.from_root(&namespace.path);
        match pattern.reach() {
            Reach::All => inside.push(line.clone()),
            Reach::Selected(folder) => folders.push(folder.from_root(&namespace.path)),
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
        folder: &namespace.path,
        patterns: &write("patterns", &all)?,
        patterns_inside: inside.as_deref(),
        folders: folders.as_deref(),
    };
    Ok(selection.paths().await?)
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
        let Self { path, action, from } = self;
        let path = output::in_one_line(path);
        match action {
            Action::Cloned => write!(f, "cloned {path}, which {from} lists"),
            Action::Copied => write!(f, "copied {path} in full, which {from} lists"),
            Action::Kept => write!(f, "kept {path}, which {from} lists"),
        }
    }
}
