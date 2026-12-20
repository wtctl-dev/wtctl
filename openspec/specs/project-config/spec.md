# project-config Specification

## Purpose

The committed file that describes a project to wtctl. This capability covers
where the file is, how it is created, and what each setting in it means. How
a setting is put to use belongs to the capability that uses it.

## Requirements

### Requirement: The init command
`wtctl init` SHALL create the project config `wtctl.yaml` at the root of the
worktree, with a project ID and a base branch, and a comment that explains
each. It SHALL work without a server, and SHALL change nothing else in the
repository.

#### Scenario: A project without a config
- **WHEN** `wtctl init` is run in a worktree that has no config
- **THEN** `wtctl.yaml` exists at the root of the worktree
- **AND** it holds the settings `project` and `base_branch`
- **AND** no other file was created or changed

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: The project ID
The setting `project` SHALL hold the project ID, which identifies the project
to wtctl. `init` SHALL make up a random one: eight lower-case letters and
digits, the first of which is a letter. Every worktree, clone or copy whose
config holds the same ID belongs to the same project.

#### Scenario: Two projects
- **WHEN** `wtctl init` is run in two repositories
- **THEN** each config holds a project ID of eight lower-case letters and
  digits that starts with a letter
- **AND** the two IDs differ

### Requirement: The base branch
The setting `base_branch` SHALL hold the name of the branch that new work
starts from. `init` SHALL take it from `--base-branch`. Without the flag, it
SHALL use the default branch of the remote `origin`, and `main` when git does
not know one. It SHALL report which branch it used and why.

#### Scenario: The flag is given
- **WHEN** `wtctl init --base-branch development` is run and the branch
  `development` exists
- **THEN** `base_branch` in the config is `development`

#### Scenario: The remote has a default branch
- **WHEN** `wtctl init` is run in a clone whose `origin` has the default
  branch `master`
- **THEN** `base_branch` in the config is `master`
- **AND** the output says that it is the default branch of `origin`

#### Scenario: Git knows no default branch
- **WHEN** `wtctl init` is run in a repository that has no remote and has a
  branch `main`
- **THEN** `base_branch` in the config is `main`

### Requirement: The base branch has to exist
When the base branch exists neither in the repository nor on `origin` as far
as git knows, `init` SHALL fail with the error code `base_branch_not_found`
and create nothing. The message SHALL name the branch and the flag that sets
another. In a repository without commits, the current branch counts as
existing.

#### Scenario: There is no such branch
- **WHEN** `wtctl init` is run in a repository that has no remote and whose
  only branch is `master`
- **THEN** the command fails with the error code `base_branch_not_found`
- **AND** the message names `main` and `--base-branch`
- **AND** no config was created

#### Scenario: A new repository
- **WHEN** `wtctl init` is run in a repository without commits whose current
  branch is `main`
- **THEN** the command succeeds

### Requirement: An existing config is left alone
When the root of the worktree holds `wtctl.yaml`, `wtctl.yml` or
`wtctl.toml`, `init` SHALL NOT create or change any file. Without
`--base-branch` it SHALL succeed and name the file it found. With it, the
command SHALL fail with the error code `config_exists`, and the message SHALL
say to edit the file.

#### Scenario: The command is run again
- **WHEN** `wtctl init` is run in a worktree that has a config
- **THEN** the command succeeds and names that config
- **AND** the file is unchanged

#### Scenario: The command is run again with a base branch
- **WHEN** `wtctl init --base-branch development` is run in a worktree that
  has a config
- **THEN** the command fails with the error code `config_exists`
- **AND** the file is unchanged

### Requirement: A config that cannot be written
When the config cannot be written, `init` SHALL fail with the error code
`config_write_failed`, and the message SHALL name the file. It SHALL NOT
leave a part of the file behind.

#### Scenario: The folder is read-only
- **WHEN** `wtctl init` is run in a worktree whose root cannot be written to
- **THEN** the command fails with the error code `config_write_failed`

### Requirement: The output of init
In JSON, `data` SHALL hold the path of the config as the string `config` and
the boolean `created`. When the config was created, it SHALL also hold the
strings `project` and `base_branch`. In human form, `init` SHALL say that the
file has to be committed.

#### Scenario: A config is created
- **WHEN** `wtctl init --json` creates a config
- **THEN** `data.created` is `true`
- **AND** `data` holds `config`, `project` and `base_branch`

#### Scenario: There is a config already
- **WHEN** `wtctl init --json` is run in a worktree that has a config
- **THEN** `data.created` is `false`
- **AND** `data` holds neither `project` nor `base_branch`

### Requirement: Finding the config
A command that needs the project config SHALL read `wtctl.yaml` or `wtctl.yml`
at the root of the current worktree. When there is no config, it SHALL fail
with the error code `config_not_found`, and the message SHALL name
`wtctl init`.

#### Scenario: There is no config
- **WHEN** `wtctl attach` is run in a worktree that has no config
- **THEN** the command fails with the error code `config_not_found`
- **AND** the message names `wtctl init`

### Requirement: A config wtctl cannot use
A command that needs the config SHALL fail with the error code
`config_invalid` when the file cannot be understood, when `project` is missing
or is not a project ID, when the file is `wtctl.toml`, which is not supported
yet, and when the folder holds more than one config. The message SHALL name
the file, or each of the files.

#### Scenario: The file is not YAML
- **WHEN** `wtctl attach` is run and `wtctl.yaml` cannot be understood
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the file and the line

#### Scenario: The project ID is missing
- **WHEN** `wtctl attach` is run and `wtctl.yaml` has no `project`
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: There are two configs
- **WHEN** `wtctl attach` is run in a worktree that has `wtctl.yaml` and
  `wtctl.yml`
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names both files

### Requirement: Commands that do not need the config
`wtctl detach`, and `wtctl status` without `--all`, SHALL work in a worktree
without a config.

#### Scenario: The branch has no config
- **WHEN** an attached worktree is switched to a branch without a config and
  `wtctl detach` is run
- **THEN** the command succeeds and the worktree is not attached
