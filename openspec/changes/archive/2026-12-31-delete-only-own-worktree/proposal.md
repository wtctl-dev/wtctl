# Proposal

## Why

When `wtctl lease` cannot create a worktree, it deletes the folder it has made for it. It goes by the path, and does not look whether the
folder there is still its own. So it can delete the worktree that another `lease` has just handed out:

1. `wtctl lease a` creates the folder `shop-1`, and runs `git worktree add` for it.
2. Git fails halfway, and deletes `shop-1` itself. This happens, for example, when `git worktree prune` or `git gc` runs at that moment.
3. `wtctl lease b` finds that `shop-1` is free, creates its worktree there and succeeds.
4. `wtctl lease a` cleans up, and deletes `shop-1` with everything in it.

The session that has leased `b` gets no error, and loses its worktree and what it has written there. Its branch and its commits stay.

The time between 2 and 4 is very short. It was reproduced by forcing this order, and never happened in thousands of leases under load. But
wtctl promises to remove only what it has created. This change corrects what phase 2 has delivered, and belongs before the first release.

## What Changes

- When a worktree cannot be created, `lease` deletes the folder only if it is still the one it has created. Otherwise, there is nothing
  left to clean up. The error is the same as today.
- wtctl runs `git worktree add` a second time, as it does when another worktree is just being added or removed, only while the folder is
  still that one.
- After git has deleted a worktree, `lease` no longer deletes an empty folder at the same path. It can be that of another `lease`.

### Out of scope

- Trying again when git has failed like this. The command fails with `git_failed`, as today.
- A person or another tool that deletes the folder of a worktree by hand while `lease` runs.

### Requirements delivered

None are new. It corrects what POOL-3 has delivered.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `leasing`: what a `lease` deletes that could not create a worktree.

## Impact

- **Code:** `src/cli/pool/free.rs`, and the second run of git in `src/cli/git/`.
- **Dependencies:** none.
- **Public interface:** none.

## Depends on

None.
