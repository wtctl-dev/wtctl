# Design

## Context

`attach` and `detach` work on the worktree that holds the current folder. `src/cli/git` runs git in the current folder, and
`folder.rs` owns `.wtctl/environment.json`, the file that names the environment of a worktree. The server never uses a path to
find a worktree, and holds no locks between requests. `folder::remove` deletes the whole `.wtctl` folder.

Git itself keeps the list of the worktrees of a repository, and refuses to check out one branch in two of them.

## Goals / Non-Goals

**Goals:**

- A lease is made of what is there: git creates and switches, `attach` sets up, `detach` takes down.
- Whatever is cut short leaves nothing that has to be repaired by hand.

**Non-Goals:**

- Guarding against somebody who runs `attach` in a free worktree at the moment in which `lease` takes it.
- Knowing which session has a lease.

## Decisions

### 1. The environment is the lease

```
                 wtctl lease <branch>
        +------+ ------------------> +--------+
        | free |                     | leased |
        +------+ <------------------ +--------+
    no environment   wtctl detach    has an environment
```

A worktree of the pool is leased as long as `.wtctl/environment.json` names an environment. The two cannot disagree, and a
folder that was deleted while it was leased is an environment without a worktree, which `status --all` and `cleanup` know.

The file counts, and not whether the server knows the environment. After the database was lost, sessions can still be at work
in worktrees that name an environment. `status` calls their state `unknown`, and `detach` frees them.

*Alternative:* a table of leases on the server, and a command `return`. The record would need rules for a lease without an
environment and an environment without a lease, and for a folder that is gone.

*Alternative:* an environment that stays in the pool and is reset. Its databases would have to be migrated again just the same.
It would keep the port numbers, and would hand the secrets of one session to the next unless they are cleared.

### 2. The mark of the pool

`.wtctl/pool.json` in a worktree says that `lease` created it. It holds

- the number of the file itself, as `environment.json` does, so that a copied folder does not count as part of the pool, and
- `free_at`, the commit at which the worktree was last let go.

`lease` asks git for the worktrees and reads the mark in each. A worktree that was moved with `git worktree move` stays in the
pool. The place of the folder means nothing, so `worktree_folder` can be changed at any time.

*Alternative:* the server keeps the list. It would need the path, or an ID in the folder, which is the mark again.

### 3. One lock for each worktree

`lease` takes a file lock on `.wtctl/pool.lock` in the worktree that it wants, without waiting, and holds it until it ends. When
another command holds it, `lease` goes on to the next worktree. Once it has the lock, it looks again whether the worktree is
free. The operating system frees the lock when the process ends, however it ends. The file is never deleted while the worktree
exists, because two processes could then lock two files of one name.

A new worktree gets its folder with `create_dir`, which only one command can win, and `git worktree add` accepts an empty
folder. A number is taken when the folder exists or git lists it, because git refuses a path that it still lists. `lease` locks
the new worktree before it writes the mark, so no other command sees it unlocked.

`detach` needs no lock. It deletes `environment.json` last, and until then nobody takes the worktree.

*Alternative:* the server decides. Between the decision and the environment, it would have to remember it, and forget it when
the CLI is killed.

### 4. The order of a lease

```
 1  is the server there? read the config on the base branch, find the branch and where it starts
 2  is the branch checked out?   in a free worktree --> only that one will do
                                 anywhere else      --> branch_in_use
 3  lock a free worktree without unfinished work, or create one at the start
 4  git switch, with -c for a new branch      fails --> the next free one, and at last a new one
 5  attach
```

Steps 1 and 2 change nothing, so most mistakes leave no trace. When step 4 or 5 fails and the worktree has no environment, `lease`
lets go of the branch, and deletes it if this run has created it. The worktree stays, free. Once there is an environment, the
rule of `attach` holds: what is there stays, and `attach` goes on with it.

When git cannot switch the new worktree either, the branch is the reason, as with `a/b` beside a branch `a`. `lease` then deletes
the new worktree again, because each attempt would leave one more behind.

Before step 5, `lease` looks at the worktree with the branch in it. The branch has to lead to the same base branch, or later
commands would not find the config. In a used worktree, what git does not ignore on this branch is a warning.

A `lease` that is killed after step 4 leaves a free worktree that has the branch. Step 2 finds it, so the same command works again.
With `--from`, it fails with `branch_exists`, which says to leave the flag out.

A new worktree is created without a branch and then switched, so new and used ones take the same way.

*Alternative:* attaching before switching. `attach` looks at the files in the worktree, such as whether git ignores an env file,
so it has to run on the right branch.

### 5. What unfinished means

One function answers for `lease`, `detach` and `status`. There is unfinished work when

- `git status --porcelain --untracked-files=normal --ignore-submodules=none` prints something. The options are there because
  settings can hide untracked files and changes in submodules;
- a merge, a rebase, a cherry-pick or a revert has not ended, because git then refuses to switch; or
- no branch is checked out, `HEAD` is not at `free_at`, and no branch, remote branch or tag contains it.

`free_at` is needed for the usual end of a task: the branch is merged with a squash and deleted. The commits in the free worktree
are then on no branch, and nobody misses them.

The answer is an enum with what was found, so that `detach` can name it. When git fails, `detach` stops before it changes
anything. `lease` passes over such a worktree, and `status --all` calls it unfinished.

*Alternative:* asking for pushed commits, as POOL-8 did. A repository without a remote could then never use a worktree again, and
commits on a branch are not lost.

### 6. Detach in the pool

```
 1  look for unfinished work    git fails --> stop
 2  ask, with the work in the question; not with --yes
 3  remove the resources and the environment on the server
 4  no unfinished work: write free_at, git switch --detach
 5  delete environment.json, and what else wtctl keeps there
```

When step 4 fails, the branch stays, and `detach` warns. After a crash, running `detach` again goes on: the server no longer knows
the environment, which `detach` accepts today.

`folder::remove` keeps three things from now on: `pool.json`, `pool.lock` and the folder `worktrees`. If one of them is there,
`.gitignore` stays too. This also protects the pool when `attach` in the main checkout fails and takes back what it did.

### 7. Git is told where to look

The functions in `src/cli/git` that ask about a worktree take its folder. Today they use the current folder, so `attach` for a
worktree elsewhere would take the main checkout for its own and copy nothing. `attach` is split: the command finds the root and
handles its flags, and the rest takes the root.

*Alternative:* `lease` changes its current folder. It is less work, and makes what a function does depend on what ran before.

### 8. Where the parts go

- `src/cli/lease.rs`: the command, its order and its output.
- `src/cli/pool/`: the mark, the lock, the search for a free worktree, and unfinished work. `status` and `detach` use it too.
- `src/cli/git/`: creating a worktree, switching, letting go, and finding a branch for `--from`.
- `crates/wtctl-platform/src/lock.rs`: a third lock, on a file in a worktree. File locks and file numbers are the only things here
  that differ between operating systems. Windows has both.
- `crates/wtctl-config/src/settings/`: `worktree_folder` as a type of its own, beside the folder of a namespace, because the
  rules differ.

Nothing depends on how a file system copies. In the main checkout, worktrees are on its file system, so `attach` can clone
caches where that is supported, and copies them in full elsewhere, such as on ext4.

### 9. Tests

- **Through the binary:** a lease and what it leaves in the main checkout; a second one after `detach`, with an ignored folder;
  two at the same time with one free worktree; the table of branches; `--from`; the failures, each with what is left; `detach`
  in the main checkout with work in the pool; and `status --all` with one of each. Snapshots of the JSON.
- **In `src/cli/pool`:** a table for unfinished work, with a deleted branch, a rebase that has stopped, and
  `status.showUntrackedFiles=no`.
- **In `wtctl-config`:** the table of configs, against the schema too.

## Risks / Trade-offs

- [`git clean -ffdx` in the main checkout deletes the whole pool, with its uncommitted work. With one `f`, git leaves the
  worktrees alone] -> The README says so.
- [A pooled worktree is inside the main checkout, so Node finds the `node_modules` of the main checkout until the worktree has its
  own] -> The README says to list `node_modules` under `copy`, or to set `worktree_folder` to a folder beside the repository.
- [`git clean -fdx` or `git stash --all` in a pooled worktree removes the mark, and the worktree leaves the pool] -> It is then like
  a worktree of another tool. Its environment shows up in `status --all`.
- [An env file that git does not ignore counts as unfinished work, so the worktree is never free] -> `attach` warns about such a
  file already, and `detach` names the reason.
- [The pool never shrinks] -> It has as many worktrees as there were leases at once. `git worktree remove` deletes a free one.
- [Files that git ignores go from one session to the next, such as logs] -> That is what keeps caches warm.
- [`main` can be behind `origin/main`] -> `--from origin/main` after `git fetch`. The help of `lease` says so.
- [Moving the main checkout breaks the links between git and its worktrees] -> As with any linked worktree, `git worktree repair`
  mends them.
