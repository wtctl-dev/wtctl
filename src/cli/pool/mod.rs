//! The worktrees that `lease` has created: which they are, how each one stands, how many there may
//! be, and handing one out without another command getting the same.
//!
//! One is leased as long as its folder names an environment. Nothing else records a lease.

mod free;
mod mark;
mod maximum;
mod unfinished;

use std::path::{Path, PathBuf};

use super::error::Error;
use super::folder::{self, Claim};
use super::git;
pub(super) use free::Free;
use mark::Mark;
pub(super) use maximum::{GrowthLock, Maximum, PoolFull};
pub(super) use unfinished::Unfinished;

/// A worktree of the pool.
pub(super) struct Pooled {
    pub(super) root: PathBuf,
    mark: Mark,
}

/// How a worktree of the pool stands.
pub(super) enum Standing {
    Leased,
    Free,
    /// It is not leased, and is not handed out either. Git can also have failed to tell whether
    /// there is unfinished work.
    Unfinished(Result<Unfinished, Error>),
}

impl Pooled {
    /// The worktree with this root, if it belongs to the pool.
    pub(super) fn find(root: &Path) -> Result<Option<Self>, Error> {
        let mark = Mark::read(root)?;
        Ok(mark.map(|mark| Self {
            root: root.to_owned(),
            mark,
        }))
    }

    /// What keeps it from being handed out once it is not leased.
    pub(super) async fn unfinished(&self) -> Result<Option<Unfinished>, Error> {
        Unfinished::find(&self.root, &self.mark.free_at).await
    }

    /// Lets go of the branch. Call it only when there is no unfinished work.
    pub(super) async fn let_go(&self) -> Result<(), Error> {
        // Its commits may be on no branch soon, and are not unfinished work then.
        let free_at = git::head(&self.root).await?;
        Mark { free_at }.write(&self.root)?;
        git::let_go(&self.root).await
    }

    fn is_leased(&self) -> Result<bool, Error> {
        Ok(match folder::read(&self.root)? {
            // The environment can be that of another worktree, but it is named.
            Claim::Environment { .. } | Claim::Copied => true,
            Claim::NoEnvironment => false,
        })
    }
}

impl Standing {
    /// How the worktree with this root stands. There is nothing when it does not belong to the
    /// pool, or cannot be read.
    pub(super) async fn of(root: &Path) -> Option<Self> {
        let pooled = Pooled::find(root).ok()??;
        if pooled.is_leased().ok()? {
            return Some(Self::Leased);
        }
        Some(match pooled.unfinished().await.transpose() {
            Some(unfinished) => Self::Unfinished(unfinished),
            None => Self::Free,
        })
    }

    /// Its name in JSON and in tables.
    pub(super) const fn as_str(&self) -> &'static str {
        match self {
            Self::Leased => "leased",
            Self::Free => "free",
            Self::Unfinished(_) => "unfinished",
        }
    }
}
