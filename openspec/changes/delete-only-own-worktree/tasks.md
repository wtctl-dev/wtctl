# Tasks

## 1. The folder

- [ ] 1.1 Hold the folder of a new worktree open, and delete it only when the one at its path is still the same. Verify that nothing else in `src/cli/pool` deletes a worktree that could not be created.
- [ ] 1.2 Add the test in which another lease takes the name. Verify that it fails without 1.1, and passes 20 times in a row with it.
- [ ] 1.3 Check by hand that no folder is left when git fails before it makes anything.
- [ ] 1.4 Run five leases at once next to `git worktree prune`, 3,000 times. Verify that every worktree that was leased is there, and that no folder is left over from a lease that failed.

## 2. Checks

- [ ] 2.1 Run the checks in `AGENTS.md`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
