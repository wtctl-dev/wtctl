use std::fmt;
use std::path::Path;

use serde::Serialize;
use wtctl_config::WorktreeFolder;

use super::args;
use super::attach::{self, Attach, Failed};
use super::client;
use super::config::{self, Committed};
use super::copies;
use super::error::Error;
use super::folder::{self, Claim};
use super::git::{self, Branch, Checkout, Listed, MainCheckout};
use super::hooks;
use super::output::{self, Warning};
use super::pool::{Free, GrowthLock, Maximum, Pooled};
use super::state::State;

#[derive(Serialize)]
pub(super) struct Lease {
    #[serde(flatten)]
    attach: Attach,
    branch: String,
    new_branch: bool,
    /// The branch that a new one started from.
    from: Option<String>,
    new_worktree: bool,
}

impl Lease {
    pub(super) fn warnings(&self) -> &[Warning] {
        self.attach.warnings()
    }
}

/// Hands out a worktree of the pool with `branch`. A new branch starts from `from`, or from the
/// base branch.
pub(super) async fn lease(
    branch: &str,
    from: Option<&str>,
    hooks: args::Hooks,
) -> Result<Lease, Error> {
    hooks::refuse_inside()?;
    let current = git::root().await?;
    if !git::is_branch_name(branch).await? {
        return Err(args::not_a_branch_name(branch));
    }
    let main_checkout = match git::main_checkout(&current).await? {
        MainCheckout::Here => current.clone(),
        MainCheckout::Elsewhere(folder) => folder,
        MainCheckout::Missing => return Err(Error::NoMainCheckout),
    };
    client::require_server().await?;
    let committed = config::committed(&current).await?;
    let source = Source::find(branch, from, &committed.branch).await?;
    let maximum = Maximum::read()?;

    // Nothing was changed until here.
    let listed = git::listed_worktrees().await?;
    let free = if let Some(holder) = holder(&listed, branch) {
        let free = take_holder(holder, branch, &current).await?;
        check_out(&free, branch, &source).await?;
        free
    } else if let Some(free) = check_out_in_free(&listed, &current, branch, &source).await {
        free
    } else {
        let new = New {
            main_checkout: &main_checkout,
            folder: committed.config.worktree_folder.as_ref(),
            current: &current,
            branch,
            source: &source,
        };
        match maximum {
            Some(maximum) => new.create_within(maximum).await?,
            None => new.create(&listed).await?,
        }
    };

    let attach = match set_up(&free, branch, committed, hooks).await {
        Ok(attach) => attach,
        Err(failed) => return Err(go_back(&free.worktree, branch, &source, failed).await),
    };
    Ok(Lease {
        attach,
        branch: branch.to_owned(),
        new_branch: source.is_new_branch(),
        from: source.start().map(|start| start.name.clone()),
        new_worktree: free.is_new,
    })
}

/// Where the branch of a lease comes from.
enum Source {
    /// The repository has it.
    Here(Branch),
    /// Only `origin` has it.
    Origin(Branch),
    /// It is a new one, which starts from this one.
    New(Branch),
}

impl Source {
    async fn find(name: &str, from: Option<&str>, base: &Branch) -> Result<Self, Error> {
        // The repository comes first. So one with another name is that of `origin`.
        let found = git::find_branch(name).await?;
        if found.is_none() && git::is_on_a_remote(name).await? {
            return Err(Error::BranchOfRemote {
                name: name.to_owned(),
            });
        }
        match (found, from) {
            (Some(_), Some(_)) => Err(Error::BranchExists(name.to_owned())),
            (Some(branch), None) if branch.name == name => Ok(Self::Here(branch)),
            (Some(branch), None) => Ok(Self::Origin(branch)),
            (None, None) => Ok(Self::New(base.clone())),
            (None, Some(from)) => match git::find_branch_anywhere(from).await? {
                Some(start) => Ok(Self::New(start)),
                None => Err(Error::BranchNotFound(from.to_owned())),
            },
        }
    }

    fn commit(&self) -> &str {
        match self {
            Self::Here(branch) | Self::Origin(branch) | Self::New(branch) => &branch.commit,
        }
    }

    /// The branch that a new one starts from.
    fn start(&self) -> Option<&Branch> {
        match self {
            Self::Here(_) => None,
            Self::Origin(start) | Self::New(start) => Some(start),
        }
    }

    fn is_new_branch(&self) -> bool {
        self.start().is_some()
    }

    fn checkout<'a>(&'a self, name: &'a str) -> Checkout<'a> {
        match self {
            Self::Here(_) => Checkout::Existing(name),
            Self::Origin(start) => Checkout::Tracking { name, start },
            Self::New(start) => Checkout::New { name, start },
        }
    }
}

/// The one worktree that has the branch. Git checks it out in no other.
fn holder<'a>(listed: &'a [Listed], branch: &str) -> Option<&'a Listed> {
    let mut listed = listed.iter();
    listed.find(|listed| listed.branch.as_deref() == Some(branch))
}

fn in_use(holder: &Listed, branch: &str) -> Error {
    Error::BranchInUse {
        branch: branch.to_owned(),
        worktree: holder.path.clone(),
        is_gone: !holder.path.exists(),
    }
}

/// Takes the worktree that has the branch.
async fn take_holder(holder: &Listed, branch: &str, current: &Path) -> Result<Free, Error> {
    let free = if folder::is_same(&holder.path, current) {
        None
    } else {
        Free::take(&holder.path).await
    };
    free.ok_or_else(|| in_use(holder, branch))
}

/// Takes the first free worktree in which git can check the branch out. The one that the command
/// runs in stays as it is.
async fn check_out_in_free(
    listed: &[Listed],
    current: &Path,
    branch: &str,
    source: &Source,
) -> Option<Free> {
    for Listed { path, .. } in listed {
        if !folder::is_same(path, current)
            && let Some(free) = Free::take(path).await
            // Something in this one can be in the way, such as a lock that git left there.
            && check_out(&free, branch, source).await.is_ok()
        {
            return Some(free);
        }
    }
    None
}

/// What it takes to add a worktree with the branch to the pool.
struct New<'a> {
    main_checkout: &'a Path,
    folder: Option<&'a WorktreeFolder>,
    /// The worktree that the command runs in.
    current: &'a Path,
    branch: &'a str,
    source: &'a Source,
}

impl New<'_> {
    async fn create(&self, listed: &[Listed]) -> Result<Free, Error> {
        self.check_out(self.add(listed).await?).await
    }

    /// Creates it only when the pool may grow. It can have to wait for that, and then takes one
    /// that has been given back since.
    async fn create_within(&self, maximum: Maximum) -> Result<Free, Error> {
        let lock = GrowthLock::take(self.main_checkout).await?;
        let listed = git::listed_worktrees().await?;
        if let Some(holder) = holder(&listed, self.branch) {
            return Err(in_use(holder, self.branch));
        }
        let free = check_out_in_free(&listed, self.current, self.branch, self.source);
        if let Some(free) = free.await {
            return Ok(free);
        }
        maximum.require_room(&lock, &listed).await?;
        let free = self.add(&listed).await?;
        // It counts from now on.
        drop(lock);
        self.check_out(free).await
    }

    async fn add(&self, listed: &[Listed]) -> Result<Free, Error> {
        Free::create(
            self.main_checkout,
            self.folder,
            listed,
            self.source.commit(),
        )
        .await
    }

    async fn check_out(&self, free: Free) -> Result<Free, Error> {
        if let Err(error) = check_out(&free, self.branch, self.source).await {
            // No worktree can have the branch. Each attempt would leave one more behind.
            free.discard().await;
            // Another `lease` can have got the branch since. Git only says that it is there.
            let listed = git::listed_worktrees().await.unwrap_or_default();
            let holder = holder(&listed, self.branch);
            return Err(holder.map_or(error, |holder| in_use(holder, self.branch)));
        }
        Ok(free)
    }
}

/// Checks the branch out. When that fails, the worktree is as free as before.
async fn check_out(free: &Free, branch: &str, source: &Source) -> Result<(), Error> {
    let switched = git::switch(&free.worktree.root, &source.checkout(branch)).await;
    if switched.is_err() {
        undo(&free.worktree, branch, source).await;
    }
    switched
}

/// Attaches the worktree. This looks at the files in it, so the branch has to be there.
async fn set_up(
    free: &Free,
    branch: &str,
    committed: Committed,
    hooks: args::Hooks,
) -> Result<Attach, Failed> {
    let root = &free.worktree.root;
    config::require_base_branch(root, branch, &committed.branch).await?;
    // What one branch ignores, another one may not.
    let left_over = if free.is_new {
        None
    } else {
        git::first_change(root).await?
    };
    let warning = left_over.map(|path| Warning {
        name: "worktree".to_owned(),
        message: format!(
            "an earlier lease left files that the branch `{branch}` does not ignore, such as \
             `{}`; delete them, or see that you do not commit them",
            output::in_one_line(&path)
        ),
    });
    let in_force = committed.into();
    match attach::set_up(root, &State::NotAttached, None, &in_force, hooks).await {
        Ok(mut attach) => {
            attach.warn(warning);
            Ok(attach)
        }
        Err(Failed { error, copies }) => Err(Failed {
            error: error.after(warning.into_iter().collect()),
            copies,
        }),
    }
}

/// Makes the worktree free again after a failure, and deletes the branch if it is new. From the
/// environment on, everything stays, and the error says how to go on.
async fn go_back(worktree: &Pooled, branch: &str, source: &Source, failed: Failed) -> Error {
    let Failed { error, copies } = failed;
    let root = &worktree.root;
    if !matches!(folder::read(root), Ok(Claim::NoEnvironment)) {
        return Error::LeasedOnly {
            worktree: root.clone(),
            branch: branch.to_owned(),
            source: Box::new(error),
        };
    }
    // The branch may not ignore them. They would count as unfinished work then, and nobody would
    // get the worktree again.
    copies::remove(root, copies).await;
    undo(worktree, branch, source).await;
    error
}

/// Lets go of the branch, and deletes it if it is new.
async fn undo(worktree: &Pooled, branch: &str, source: &Source) {
    // Another command can have created a branch of this name since. It is not here then.
    let is_here = matches!(git::branch(&worktree.root).await, Ok(Some(here)) if here == branch);
    // If one of these fails, the next lease finds the worktree with its branch, and goes on.
    // Git also reports a failure when it has let go, and only a hook has failed.
    let _ = worktree.let_go().await;
    if is_here && source.is_new_branch() {
        let _ = git::delete_branch(branch).await;
    }
}

impl fmt::Display for Lease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            attach,
            branch,
            new_branch: _,
            from,
            new_worktree,
        } = self;
        let new = if *new_worktree {
            "the new worktree "
        } else {
            ""
        };
        write!(f, "leased {new}{} on the ", attach.worktree())?;
        match from {
            Some(from) => write!(f, "new branch {branch}, which starts from {from}")?,
            None => write!(f, "branch {branch}")?,
        }
        write!(f, "\n{attach}")
    }
}
