# Spec Delta

## ADDED Requirements

### Requirement: The worktree a command works on
A command that works on a worktree SHALL work on the one that contains the
current folder, whichever of its folders that is. Outside a git worktree,
which includes a bare repository and the inside of a `.git` folder, it SHALL
fail with the error code `not_in_worktree`.

#### Scenario: A folder inside a worktree
- **WHEN** such a command is run in a folder below the root of a worktree
- **THEN** it does the same as at the root of that worktree

#### Scenario: Outside a repository
- **WHEN** such a command is run in a folder that is in no git repository
- **THEN** it fails with the error code `not_in_worktree`

#### Scenario: A bare repository
- **WHEN** such a command is run in the folder of a bare repository
- **THEN** it fails with the error code `not_in_worktree`

### Requirement: A failure of git
When a command needs git, and git is not installed or fails in a way the
command does not expect, the command SHALL fail with the error code
`git_failed`. The message SHALL say that git is missing, or hold what git
printed.

#### Scenario: Git is not installed
- **WHEN** a command that works on a worktree is run and there is no `git`
  on the `PATH`
- **THEN** it fails with the error code `git_failed`
- **AND** the message says that git was not found
