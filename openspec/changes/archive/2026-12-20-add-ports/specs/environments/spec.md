# Spec Delta

## ADDED Requirements

### Requirement: Ports in status
`wtctl status` without `--all` SHALL show the ports that the environment of the
worktree has, also those that the config no longer asks for. It SHALL NOT make
any. In JSON, `data` SHALL also hold `ports`, a list of objects with the strings
`namespace` and `name`, the name of the variable, and the number `port`, sorted
by the first two. It is empty when the worktree is not attached.

#### Scenario: An environment with a port
- **WHEN** the variable `PORT` of `web` has the port 21374 and
  `wtctl status --json` is run
- **THEN** `data.ports` is `[{"namespace":"web","name":"PORT","port":21374}]`

#### Scenario: The human form
- **WHEN** the same environment is reported without `--json`
- **THEN** the output names `web.PORT` and `21374`

#### Scenario: A branch without a config
- **WHEN** `wtctl status` is run in an attached worktree for which there is no
  config
- **THEN** the command succeeds and shows the ports

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl status --json` is run in a worktree that is not attached
- **THEN** `data.ports` is an empty list

## MODIFIED Requirements

### Requirement: Attaching again
In a worktree that is attached, `attach` SHALL keep the environment, with and
without `--override`, and SHALL report it. It SHALL change nothing, except that
it makes generated values that are missing or whose generator was changed, and
that `--config` and `--default-config` change which config the worktree uses.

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

#### Scenario: The config asks for a new port
- **WHEN** a worktree is attached, a port is added to the config in force, and
  `wtctl attach` is run in the worktree
- **THEN** `wtctl status` shows the new port

#### Scenario: The config cannot be used
- **WHEN** a worktree is attached, the config in force breaks a rule, and
  `wtctl attach` is run in the worktree
- **THEN** the command fails with the error code `config_invalid`
- **AND** the worktree is attached to the same environment as before
