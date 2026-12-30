# Tasks

## 1. The folder

- [x] 1.1 Hold the folder of a new worktree open, and delete it only when the one at its path is still the same. Verify that nothing else in `src/cli/pool` deletes a worktree that could not be created.
- [x] 1.2 Add the test in which another lease takes the name. Verify that it fails without 1.1, and passes 20 times in a row with it.
- [x] 1.3 Check by hand that no folder is left when git fails before it makes anything.
- [x] 1.4 Run five leases at once next to `git worktree prune`, 3,000 times. Verify that every worktree that was leased is there, and that no more folders are left over from leases that failed than without this change.
- [x] 1.5 Compare the folder again before the empty folder is deleted, and before `git worktree add` is run again. Verify with a test for each that fails without it, and with both orders of three leases that the review has found.

## 2. Checks

- [x] 2.1 Run the checks in `AGENTS.md`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
