# Proposal

## Why

wtctl gives a worktree its environment, but somebody else has to create the worktree. Every new one starts without
installed dependencies and with a cold build cache, and is thrown away after the task. With `wtctl lease`, wtctl hands out
worktrees itself and uses them again, so they stay warm.

This change belongs to phase 2, and is the first of it.

## What Changes

```sh
wtctl lease login-page                    # a worktree on the new branch login-page, with its environment
wtctl lease login-page --from release-2   # the new branch starts from another one than the base branch
wtctl detach                              # removes the environment, and the worktree is free again
```

- `wtctl lease <branch>` takes a free worktree from the pool, or creates one when none is free. It checks out the branch
  there, creates the branch when there is none, and does what `wtctl attach` does.
- The pool is the set of worktrees that `lease` created. One is leased as long as it has an environment, and free
  otherwise. There is no other record of a lease.
- `wtctl detach` gives a pooled worktree back. It also lets go of the branch, so that it can be checked out elsewhere.
  Installed dependencies and build caches stay. There is no command `return`.
- A pooled worktree with unfinished work, such as uncommitted changes, is not handed out. `detach` names the work in its
  question. With `--yes`, it does not ask, and warns. It never deletes the work.
- `wtctl status` and `wtctl status --all` say which worktrees belong to the pool, and which are free, leased or
  unfinished.
- New worktrees are in `.wtctl/worktrees` in the main checkout. The setting `worktree_folder` of the project config chooses
  another folder.
- `wtctl detach` no longer removes the whole `.wtctl` folder. In the main checkout, that would delete the pool.
- The agent skill says when to use `wtctl lease`.

### Out of scope

- A maximum size of the pool. It needs settings of the user, which wtctl does not have yet.
- Fetching. `lease` starts from what the clone has. `git fetch` and `--from origin/main` give the newest state.
- Bringing new commits into a branch during the work. Git does that.
- Deleting pooled worktrees. `git worktree remove` does that for a free one, and refuses when there is unfinished work.
- Leasing in a repository without a main checkout, such as a bare one.
- Hooks, and taking worktrees back from sessions that have ended without `detach` (phase 4).

### Requirements delivered

- **POOL-1**, **POOL-2** and **POOL-7**.
- **POOL-3**, without the maximum. The maximum moves to a later phase, together with its part of CFG-10.
- **POOL-4**, with `wtctl detach` in place of `wtctl return`.
- **POOL-8**, for uncommitted work and for commits that are on no branch. Commits that are not pushed stay in the
  repository on their branch, so they do not keep a worktree out of the pool.
- **ENV-14** and **CLI-6**, without `return`.

`docs/prd.md` is corrected to match, and these change with it:

- **ENV-5** is removed, because git can do it.
- **HK-1** and **HK-2** lose the lease and return hooks. Every lease creates an environment and every `detach` destroys it,
  so the hooks for create and destroy are enough.
- **POOL-5** and **POOL-9** are removed. Both need an environment that outlives its lease.
- The concepts of pool and lease, the lifecycle points, and the parts on reusing worktrees follow.

### Open questions settled

- "Where does wtctl create worktrees when the project config does not say?" In `.wtctl/worktrees` in the main checkout.

## Capabilities

### New Capabilities

- `leasing`: the pool of worktrees, the command that hands one out, and how a worktree is given back.

### Modified Capabilities

- `environments`: what `detach` leaves in `.wtctl`, and that only git writes into `.git`.
- `resources`: the warnings of `detach` can be about the worktree.
- `project-config`: the setting `worktree_folder`.
- `agent-skill`: what the skill says about leasing.

## Impact

- **Code:** a new command and a new module for the pool in `src/cli`. The functions that ask git get the folder to ask in,
  because `lease` works on another worktree than the current one. `wtctl-config` reads the new setting, and
  `wtctl-platform` gets one more file lock.
- **Public interface:** the command `lease`; the setting `worktree_folder`; the error codes `branch_exists`,
  `branch_not_found`, `branch_in_use` and `no_main_checkout`; and the field `pool` in the JSON of `status` and `detach`.
  Fields are only added, so `schema_version` stays.
- **Server and database:** unchanged.
- **Dependencies:** none are new.

## Depends on

None
