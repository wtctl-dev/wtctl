# Tasks

## 1. The second try

- [x] 1.1 Run a git command again when git could not read the entry of a worktree, in `git_in`. Verify with 3,000 rounds of five leases at once that none fails with `git_failed`.
- [x] 1.2 Add the test with an entry that is broken while `wtctl lease` runs. Verify that it fails without 1.1, and passes 20 times in a row with it.
- [x] 1.3 Check by hand that `wtctl lease` with an entry that stays broken fails with `git_failed` and names the file, and that a refused `switch` is not tried again.

## 2. Checks

- [x] 2.1 Run the checks in `AGENTS.md`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
