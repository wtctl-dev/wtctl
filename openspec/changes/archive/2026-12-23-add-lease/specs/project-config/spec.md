# Spec Delta

## ADDED Requirements

### Requirement: The folder for new worktrees
A root config of either form MAY hold `worktree_folder`, the folder in which `wtctl lease` creates worktrees. It SHALL be
relative to the root of the main checkout, with `/` between its parts, and MAY start with one or more `..`. An included config
SHALL NOT hold it.

#### Scenario: Beside the repository
- **WHEN** the root config holds `worktree_folder: ../worktrees`
- **THEN** the config is valid

#### Scenario: In an included config
- **WHEN** `apps/web/wtctl.yaml` is included and holds `worktree_folder`
- **THEN** `wtctl validate` fails and names the setting

### Requirement: A folder for worktrees that wtctl cannot use
A config SHALL NOT be valid when `worktree_folder` is empty, is absolute, starts with `~`, names the main checkout itself, has
`..` after another part, has `.git` or `.wtctl` as a part in upper or lower case, or holds a line break or a NUL character. The
message SHALL say what is wrong with it.

#### Scenario: The home folder
- **WHEN** the root config holds `worktree_folder: ~/worktrees`
- **THEN** the config is not valid, and the message says that the folder is relative to the main checkout

#### Scenario: A folder of wtctl
- **WHEN** the root config holds `worktree_folder: .wtctl/copies`
- **THEN** the config is not valid
