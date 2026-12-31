# environments Specification Delta

## MODIFIED Requirements

### Requirement: Cleanup in any folder
`cleanup` SHALL work in any folder: in a worktree of any project, and in a
folder that is not in a git worktree. It SHALL remove an environment of
another project than the one of the folder it is run in.

#### Scenario: Outside a repository
- **WHEN** the clone of an attached worktree is deleted, and `wtctl cleanup` is
  run with its environment's ID in a folder that is in no repository
- **THEN** the environment is removed

#### Scenario: A linked worktree whose repository is gone
- **WHEN** a linked worktree is attached, its repository is deleted, and
  `wtctl cleanup` is run with its environment's ID in the linked worktree
- **THEN** the environment is removed

#### Scenario: Git 2.56 or newer
- **WHEN** the same is done, and git says `gitfile does not point to a valid
  repository` in place of `not a git repository`
- **THEN** the environment is removed
