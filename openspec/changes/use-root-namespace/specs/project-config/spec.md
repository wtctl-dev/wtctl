# Spec Delta

## MODIFIED Requirements

### Requirement: The init command
`wtctl init` SHALL create the project config `wtctl.yaml` at the root of the
worktree, with a project ID, a base branch and one namespace, and a comment
that explains each. The namespace SHALL be called `root`, SHALL have the root of
the repository as its folder, and SHALL have no variables. `init` SHALL work
without a server, and SHALL change nothing else in the repository.

#### Scenario: A project without a config
- **WHEN** `wtctl init` is run in a worktree that has no config
- **THEN** `wtctl.yaml` exists at the root of the worktree
- **AND** it holds the settings `project`, `base_branch` and `namespaces`
- **AND** no other file was created or changed

#### Scenario: The new config is valid
- **WHEN** `wtctl init` has created a config and `wtctl validate` is run
- **THEN** the command succeeds

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: The name of a namespace
The name of a namespace SHALL consist of lower-case letters, digits and
hyphens, SHALL start with a letter, and SHALL be at most 32 characters long.
Only the namespace whose folder is `.` SHALL be called `root`, and it MAY have
any other name.

#### Scenario: A name with a capital
- **WHEN** a namespace is called `Web`
- **THEN** the config is not valid

#### Scenario: Another folder is called root
- **WHEN** the namespace `root` has the `path` `apps/web`, or the included config
  `apps/web/wtctl.yaml` holds `namespace: root`
- **THEN** the config is not valid
- **AND** the message says that the name is for the folder `.`

### Requirement: A folder behind a symbolic link
`wtctl validate` SHALL fail with the error code `config_invalid` when the folder
of a namespace is a symbolic link or lies behind one, because wtctl tells folders
apart by their names, and such a folder has two. The message SHALL name the real
folder when that is in the worktree.

#### Scenario: A symbolic link
- **WHEN** the `path` of a namespace is `web`, which is a symbolic link to
  `apps/web`, and `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `apps/web`
