# Spec Delta

## ADDED Requirements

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
