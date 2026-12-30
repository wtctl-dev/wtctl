# Proposal

## Why

`wtctl lease` can fail when another worktree of the repository is added or removed at the same moment:

```
error[git_failed]: `git` said: fatal: failed to read '.git/worktrees/main-1/locked': No such file or directory
```

Git keeps a folder for each worktree in `.git/worktrees`. Several git commands read all of these folders, and give up when one of them
is only half written, or gone since. This lasts for less than a millisecond, and the same command works right after.

It happened 3 times in 3,000 rounds of five leases at once. The agent that gets the error did nothing wrong, and cannot tell from the
message that it only has to try again. It is also why the test `leases_at_once_keep_to_the_maximum` fails now and then.

Running several agents at once is what wtctl is for. This change corrects what phase 2 has delivered, and belongs before the first release.

## What Changes

- When git fails because the entry of a worktree was just being added or removed, wtctl runs the same git command again, for up to a
  second. Only when that does not help does the command fail, with the same error as today.
- This holds for every wtctl command that uses git, and not only for `lease`. `status` and `suspend` list the worktrees too. The other
  worktree can also come from git itself, or from the tool that runs the agents.

### Out of scope

- Other failures of git, such as a lock that another git command holds. They are reported at once, as today.
- Repairing an entry that stays broken. Git names the file.

### Requirements delivered

None are new. It corrects what POOL-2 and POOL-3 have delivered.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cli`: a failure of git while the worktrees of the repository change.

## Impact

- **Code:** `src/cli/git/mod.rs`.
- **Dependencies:** none.
- **Public interface:** none, apart from commands that failed and now succeed. With an entry that stays broken, a command takes up to a
  second longer for each git command that fails because of it.

## Depends on

None.
