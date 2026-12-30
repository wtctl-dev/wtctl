# cli Specification Delta

## ADDED Requirements

### Requirement: Worktrees that change meanwhile
A command SHALL NOT fail because another worktree of the repository is added or removed at the same moment, whether by wtctl or by
another tool. When git cannot read what it keeps about a worktree, or cannot add an entry of its own because of this, wtctl SHALL
run the same git command again, for up to a second. When git still cannot, the command SHALL fail with the error code `git_failed`
and hold what git printed. Any other failure of git SHALL be reported without another try.

#### Scenario: A worktree is being added
- **WHEN** `wtctl lease fix-search` is run while git cannot read the entry of another worktree, and the entry is gone or complete a moment
  later
- **THEN** the command succeeds

#### Scenario: An entry that stays broken
- **WHEN** git cannot read the entry of a worktree, this does not change, and `wtctl lease fix-search` is run
- **THEN** the command fails with the error code `git_failed`, and the message names the file that git could not read
