# Spec Delta

## MODIFIED Requirements

### Requirement: Finding the config
A command that needs the project config SHALL use the one that is in force.
That is the root config and the included ones as they are committed on the base
branch. When the base branch has no root config, it SHALL be the root config of
the current worktree, with the included ones there. When there is none either,
the command SHALL fail with the error code `config_not_found`, and the message
SHALL name `wtctl init`.

#### Scenario: There is no config
- **WHEN** `wtctl attach` is run in a worktree that has no config, and the base
  branch has none
- **THEN** the command fails with the error code `config_not_found`
- **AND** the message names `wtctl init`

#### Scenario: A branch changes the config
- **WHEN** a worktree is on a branch that changes a variable in `wtctl.yaml`,
  and `wtctl env` is run
- **THEN** it prints the value that is committed on the base branch

#### Scenario: A branch from before the config
- **WHEN** `main` has a config, and `wtctl attach` is run in a worktree on a
  branch that has none
- **THEN** the worktree is attached

#### Scenario: A new project
- **WHEN** `wtctl init` has created a config that is not committed, and
  `wtctl attach` is run
- **THEN** the worktree is attached

#### Scenario: The base branch changes
- **WHEN** a change to a variable is committed on the base branch and
  `wtctl env` is run in a worktree on another branch
- **THEN** it prints the new value

### Requirement: The output of validate
When the config is valid, `data` SHALL hold its path as the string `config`,
and `namespaces`, a list of objects with the strings `name` and `path`, sorted
by name. `in_force` SHALL name the root config that is in force for the
worktree. The human form SHALL say the same, and SHALL say so when the config
that was checked differs from the one in force.

#### Scenario: A config with one namespace
- **WHEN** `wtctl validate --json` is run on a config that `wtctl init` created
- **THEN** `data.namespaces` is `[{"name":"app","path":"."}]`

#### Scenario: The config differs from the one in force
- **WHEN** a worktree has a changed `wtctl.yaml`, the base branch `main` has
  one too, and `wtctl validate` is run
- **THEN** the file in the worktree is checked
- **AND** the output says that `main:wtctl.yaml` is in force

## ADDED Requirements

### Requirement: No second config for a project
When the worktree has no config, but the base branch that wtctl asks or the
branch that `--base-branch` names has one, `init` SHALL do what it does when
the worktree has one, whether or not wtctl can use that config. It SHALL name
the file as git does, such as `main:wtctl.yaml`.

#### Scenario: A branch from before the config, and init
- **WHEN** `main` has a config, and `wtctl init` is run in a worktree on a
  branch that has none
- **THEN** the command succeeds and names `main:wtctl.yaml`
- **AND** no config was created

#### Scenario: Another base branch is given
- **WHEN** `wtctl init --base-branch development` is run in the same worktree
- **THEN** the command fails with the error code `config_exists`
- **AND** no config was created

### Requirement: The base branch that is asked
The base branch SHALL be the one that the root config in the current worktree
names. When the worktree has no config, or it names none, it SHALL be the one
that `wtctl init` would choose without a flag. wtctl SHALL use the branch of
that name in the repository, and the one of `origin` when there is no such
branch. When there is neither, the base branch counts as having no config.

#### Scenario: The branch is only on the remote
- **WHEN** the repository has no branch `main`, and `origin` has one with a
  config
- **THEN** the config of `origin` is in force

#### Scenario: The repository and the remote differ
- **WHEN** the repository and `origin` both have the branch `main`, with
  different configs
- **THEN** the config of the branch in the repository is in force

### Requirement: A base branch that cannot be told
When the root config in the worktree cannot be read far enough to tell which
base branch it names, the command SHALL fail with the error code
`config_invalid` and SHALL NOT use another branch in its place. Any other
problem of that config SHALL NOT matter here.

#### Scenario: A config that is being edited
- **WHEN** the config in the worktree is not valid YAML, `base_branch: develop`
  can still be read in it, and `wtctl env` is run
- **THEN** it prints the value that is committed on `develop`

#### Scenario: Nobody can tell the base branch
- **WHEN** the config in the worktree cannot be read up to its `base_branch` and
  `wtctl env` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the file in the worktree

### Requirement: No contact with a remote
wtctl SHALL NOT fetch in order to read the config.

#### Scenario: The remote cannot be reached
- **WHEN** `origin` cannot be reached and `wtctl env` is run in an attached
  worktree
- **THEN** the command succeeds

### Requirement: The name of a file on a branch
Where wtctl names a config that it read from a branch, it SHALL use git's form,
`<branch>:<path>`, such as `main:apps/web/wtctl.yaml` or
`origin/main:wtctl.yaml`.

#### Scenario: A problem on the base branch
- **WHEN** the config on `main` breaks a rule and `wtctl attach --json` is run
  in a worktree on another branch
- **THEN** `file` of the problem is `main:wtctl.yaml`

### Requirement: Another config for one worktree
In a worktree for which `wtctl attach --config <file>` was run, every command
that needs the config SHALL use that file, as it is on the disk, with the
configs it includes. Folders in it SHALL be relative to the root of the
worktree. Other worktrees SHALL NOT be affected.

#### Scenario: Trying a change
- **WHEN** a worktree has a changed `wtctl.yaml`,
  `wtctl attach --config wtctl.yaml` has been run at its root, and `wtctl env`
  is run
- **THEN** it prints the value from the worktree

#### Scenario: Another worktree
- **WHEN** one worktree uses a file of its own and `wtctl env` is run in
  another
- **THEN** it prints the value from the base branch

#### Scenario: The file is gone
- **WHEN** the file that a worktree uses was deleted and `wtctl env` is run
- **THEN** the command fails with the error code `config_not_found`
- **AND** the message names the file and `wtctl attach --default-config`

### Requirement: What validate checks
`wtctl validate` SHALL check files on the disk: the one chosen with `--config`,
or else the root config of the current worktree, and those it includes. It
SHALL NOT fail because of the config on the base branch, also when git cannot
read that one.

#### Scenario: The base branch has a broken config
- **WHEN** the config on the base branch breaks a rule, the worktree has a
  corrected one, and `wtctl validate` is run
- **THEN** the command succeeds

### Requirement: A config in force that cannot be used
When the config in force cannot be used, `wtctl validate` SHALL say why. In
JSON, `in_force_error` SHALL hold the same fields as the `error` of a command
that fails because of it, and SHALL be `null` otherwise. `in_force` SHALL be
`null` when the file cannot be told.

#### Scenario: The reason is shown
- **WHEN** the config on `main` breaks a rule, the worktree has a corrected one,
  and `wtctl validate --json` is run
- **THEN** `data.in_force` is `main:wtctl.yaml`
- **AND** `data.in_force_error.problems` holds the problem

### Requirement: A config that is a symbolic link
`wtctl validate` SHALL fail with the error code `config_invalid` when the root
config of the worktree or an included one is a symbolic link, because it could
not be read from the base branch. This SHALL NOT hold for a file that was chosen
with `--config`.

#### Scenario: A linked config
- **WHEN** `wtctl.yaml` is a symbolic link to a valid config and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `wtctl.yaml`
