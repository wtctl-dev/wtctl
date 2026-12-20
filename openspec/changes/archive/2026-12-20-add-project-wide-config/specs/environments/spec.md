# Spec Delta

## MODIFIED Requirements

### Requirement: Attaching again
In a worktree that is attached, `attach` SHALL keep the environment, with and
without `--override`, and SHALL report it. It SHALL change nothing, except that
`--config` and `--default-config` change which config the worktree uses.

#### Scenario: Attach is run twice
- **WHEN** `wtctl attach` is run in a worktree that is attached
- **THEN** the command succeeds and reports the same environment as before

#### Scenario: Override in an attached worktree
- **WHEN** `wtctl attach --override` is run in a worktree that is attached
  and is not a copy
- **THEN** the worktree keeps its environment

#### Scenario: Attach without the flag keeps the choice
- **WHEN** a worktree was attached with `--config wtctl.yaml` and
  `wtctl attach` is run in it
- **THEN** the worktree goes on using that file

### Requirement: The output of attach and detach
In JSON, `data` of both commands SHALL hold the path of the worktree as the
string `worktree`, and `environment`. For `attach` that is the environment's
ID, the boolean `created` SHALL say whether the environment is new, and
`config` SHALL be the file chosen with `--config`, or `null`. For `detach`,
`environment` is the ID of the one that was removed, or `null` when the
worktree was not attached.

#### Scenario: A new environment
- **WHEN** `wtctl attach --json` gives a worktree an environment
- **THEN** `data.environment` is its ID and `data.created` is `true`

#### Scenario: The environment was there
- **WHEN** `wtctl attach --json` is run in an attached worktree
- **THEN** `data.created` is `false`

#### Scenario: Nothing was attached
- **WHEN** `wtctl detach --json` is run in a worktree that is not attached
- **THEN** `data.environment` is `null`

## ADDED Requirements

### Requirement: Choosing a config
`wtctl attach --config <file>` SHALL record the file in the worktree, with or
without an environment already there. It SHALL record nothing when the config is
not valid, or when there is no such file, which is the error code
`config_not_found`. A file inside the worktree SHALL still be found after the
worktree was moved.

#### Scenario: An attached worktree
- **WHEN** `wtctl attach --config wtctl.yaml` is run in an attached worktree
- **THEN** the worktree keeps its environment and uses that file

#### Scenario: The file is not valid
- **WHEN** `wtctl attach --config wtctl.yaml` is run in an attached worktree
  and the file breaks a rule
- **THEN** the command fails with the error code `config_invalid`
- **AND** the worktree uses the config it used before

#### Scenario: The worktree is moved
- **WHEN** a worktree that was attached with `--config wtctl.yaml` is renamed
  and `wtctl env` is run in it
- **THEN** it uses the file in the renamed folder

### Requirement: Going back to the config in force
`wtctl attach --default-config` SHALL end the choice, and the worktree SHALL
use the config that is in force for the project. `--config` together with
`--default-config` SHALL be a command line wtctl cannot accept.

#### Scenario: Ending a trial
- **WHEN** a worktree was attached with `--config wtctl.yaml`,
  `wtctl attach --default-config` is run, and then `wtctl env`
- **THEN** it prints the value from the base branch
- **AND** the worktree has the environment it had

#### Scenario: Detaching
- **WHEN** a worktree was attached with `--config wtctl.yaml`, and is detached
  and attached again without a flag
- **THEN** it uses the config that is in force for the project

### Requirement: A chosen config in status
In JSON, each worktree that `wtctl status` reports SHALL also hold `config`,
the file chosen with `--config`, or `null`. In human form, `wtctl status` SHALL
name the file when there is one.

A worktree whose environment belongs to another project than the one of the
config SHALL NOT count as `unknown`.

#### Scenario: A worktree with a config of its own
- **WHEN** a worktree was attached with `--config wtctl.yaml` and
  `wtctl status` is run in it
- **THEN** the output names that file

#### Scenario: The chosen config is of another project
- **WHEN** an attached worktree is attached again with `--config` and a file with
  another project ID, and `wtctl status --all --json` is run in it
- **THEN** the `state` of the worktree is `attached`

#### Scenario: Any other worktree
- **WHEN** a worktree was attached without the flag and `wtctl status --json`
  is run in it
- **THEN** `data.config` is `null`
