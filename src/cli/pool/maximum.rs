use std::fmt;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use tokio::task::spawn_blocking;
use wtctl_config::UserSettings;
use wtctl_platform::WorktreeLock;

use super::super::error::Error;
use super::super::folder::{self, GROWTH_LOCK, failed, refuse_link};
use super::super::git::{self, Listed};
use super::super::output;
use super::{Free, Pooled, Standing};

/// How many worktrees the pool of a repository may have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::cli) struct Maximum {
    size: NonZeroUsize,
    /// The file that says so.
    file: PathBuf,
}

/// Held by the one command that may count the worktrees of the pool and add one. Two that count
/// at the same time would both create the last one.
pub(in crate::cli) struct GrowthLock {
    _lock: WorktreeLock,
}

/// Why the pool gets no further worktree.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::cli) struct PoolFull {
    maximum: Maximum,
    count: Count,
}

/// How the worktrees of the pool stand.
#[derive(Debug, Default, PartialEq, Eq)]
struct Count {
    leased: usize,
    free: usize,
    unfinished: usize,
    /// Those that git or wtctl cannot read, such as one whose file `.git` is gone.
    broken: Vec<PathBuf>,
}

impl Maximum {
    /// What the user has set. Without it, there is no maximum.
    pub(in crate::cli) fn read() -> Result<Option<Self>, Error> {
        let Some(file) = wtctl_platform::user_settings() else {
            return Ok(None);
        };
        let settings = UserSettings::read(&file).map_err(Error::SettingsInvalid)?;
        Ok(settings.pool.max_size.map(|size| Self { size, file }))
    }

    /// Fails when the pool may not grow. `listed` are the worktrees of the repository by now.
    pub(in crate::cli) async fn require_room(
        self,
        _: &GrowthLock,
        listed: &[Listed],
    ) -> Result<(), Error> {
        let count = Count::of(listed).await;
        if count.all() < self.size.get() {
            return Ok(());
        }
        let maximum = self;
        Err(Error::PoolFull(PoolFull { maximum, count }))
    }
}

impl GrowthLock {
    /// Waits until no other command has it, and says so when it has to.
    pub(in crate::cli) async fn take(main_checkout: &Path) -> Result<Self, Error> {
        let path = folder::open(main_checkout)?.join(GROWTH_LOCK);
        refuse_link(&path)?;
        let not_locked = |error| failed("lock", path.clone(), error);
        if let Some(lock) = WorktreeLock::try_acquire(&path).map_err(not_locked)? {
            return Ok(Self { _lock: lock });
        }
        output::progress("waiting for another `wtctl lease` that adds a worktree to the pool");
        let taken = spawn_blocking({
            let path = path.clone();
            move || WorktreeLock::acquire(&path)
        });
        let taken = taken.await.map_err(io::Error::other).flatten();
        let lock = taken.map_err(not_locked)?;
        Ok(Self { _lock: lock })
    }
}

impl Count {
    /// Counts each worktree whose folder is there.
    async fn of(listed: &[Listed]) -> Self {
        let mut count = Self::default();
        for Listed { path, .. } in listed {
            if !matches!(Pooled::find(path), Ok(Some(_))) {
                continue;
            }
            // Git would take a folder that is no worktree any more for a part of the main checkout.
            if !git::is_repository(path) {
                count.broken.push(path.clone());
                continue;
            }
            // This comes first. While git checks the branch out, there seem to be changes.
            if matches!(Free::is_taken(path), Ok(true)) {
                count.leased += 1;
                continue;
            }
            match Standing::of(path).await {
                Some(Standing::Leased) => count.leased += 1,
                Some(Standing::Free) => count.free += 1,
                Some(Standing::Unfinished(_)) => count.unfinished += 1,
                None => count.broken.push(path.clone()),
            }
        }
        count
    }

    const fn all(&self) -> usize {
        self.leased + self.free + self.unfinished + self.broken.len()
    }
}

impl fmt::Display for PoolFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            maximum: Maximum { size, file },
            count,
        } = self;
        let Count {
            leased,
            free,
            unfinished,
            broken,
        } = count;
        write!(
            f,
            "the pool is full: `pool.max_size` in {} is {size}, and there are {leased} leased, \
             {free} free and {unfinished} with unfinished work",
            file.display()
        )?;
        if !broken.is_empty() {
            write!(f, ", and {} that cannot be read", broken.len())?;
        }
        f.write_str("; `wtctl status --all` shows which is which")?;
        if *leased > 0 {
            f.write_str("; `wtctl detach` in a leased one gives it back")?;
        }
        if *free > 0 {
            f.write_str(
                "; a free one is not handed out when the command runs in it, or when git cannot \
                 check the branch out there",
            )?;
        }
        if *unfinished > 0 {
            f.write_str(
                "; one with unfinished work is free once that is committed to a branch or removed",
            )?;
        }
        for path in broken {
            write!(
                f,
                "; {} is no worktree any more, or cannot be read, and still takes a place; delete \
                 it if you need nothing in it",
                path.display()
            )?;
        }
        Ok(())
    }
}
