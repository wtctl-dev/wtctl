# Spec Delta

## ADDED Requirements

### Requirement: Attach sets up the resources
`attach` SHALL set up every resource of the config in force, of every namespace. When it
succeeds, each of them SHALL be ready.

#### Scenario: A new worktree
- **WHEN** the config declares the resource `dev` in `api` and `web`, and `wtctl attach` is
  run in a worktree that is not attached
- **THEN** both resources are ready when the command ends

#### Scenario: Attach with another config
- **WHEN** a worktree is attached, and `wtctl attach --config` names a file without the
  resource `dev`
- **THEN** `dev` is removed, and the output says so

### Requirement: Attach that fails at a resource
When `attach` fails after it has recorded a resource, the worktree SHALL be attached, and the
next `attach` SHALL go on in the same environment. When it fails before, a worktree that was
not attached SHALL stay so, and the server SHALL have no new environment.

#### Scenario: A resource cannot be created
- **WHEN** `wtctl attach` is run in a worktree that is not attached, and the only resource
  cannot be created
- **THEN** the command fails with the error code `resource_failed`
- **AND** `wtctl status` says that the worktree is attached and the resource unfinished

#### Scenario: The check fails
- **WHEN** the same is run, and the program that the resource needs is missing
- **THEN** the worktree is not attached

### Requirement: A value that a resource needs
When a setting of a resource refers to a value that the shell or the vault does not have, or
that cannot be decrypted, `attach` SHALL fail with the error code `value_missing` before it
creates or removes a resource. The message SHALL list all such values, and for each of the
vault the command that stores it.

#### Scenario: Two values are missing
- **WHEN** one resource refers to `${vault.PG_ADMIN}` and another to `${shell.DB_HOST}`, and
  neither value is there
- **THEN** `wtctl attach` fails with the error code `value_missing`
- **AND** the message names `DB_HOST` and `wtctl vault set PG_ADMIN`

#### Scenario: Through a variable
- **WHEN** a setting holds `${ADMIN}`, that variable holds `${vault.PG_ADMIN}`, and nothing is
  stored
- **THEN** `wtctl attach` fails with the error code `value_missing`

### Requirement: Resources in the output of attach
In JSON, `data` of `wtctl attach` SHALL also hold `resources`, a list of objects with the strings
`namespace`, `name`, `kind` and `action`, sorted by the first two. `action` is `kept`,
`created`, `finished`, `rebuilt` or `removed`. The human form SHALL name every one that was
not kept.

#### Scenario: One is new and one is gone
- **WHEN** `test` was added to the config and `dev` taken out, both of `api`, and
  `wtctl attach --json` is run
- **THEN** the `action` of `dev` is `removed`, and that of `test` is `created`

#### Scenario: A rebuilt database
- **WHEN** a setting of `dev` was changed and `wtctl attach` is run
- **THEN** the output names `api.dev` and says that it is new, without what it held before

### Requirement: Resources in status
`wtctl status` without `--all` SHALL show the resources that the environment has. In JSON,
`data` SHALL also hold `resources`, a list of objects with the strings `namespace`, `name`,
`kind` and `state`, sorted by the first two. `state` is `ready` or `unfinished`. The command
SHALL NOT contact a resource, and SHALL NOT show a secret.

#### Scenario: An unfinished resource
- **WHEN** `attach` failed while it created `api.dev`, and `wtctl status` is run
- **THEN** the output names `api.dev`, says that it is unfinished, and names `wtctl attach`

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl status --json` is run in a worktree that is not attached
- **THEN** `data.resources` is an empty list

## MODIFIED Requirements

### Requirement: Attaching again
In a worktree that is attached, `attach` SHALL keep the environment, with and
without `--override`, and SHALL report it. It SHALL change nothing, except that
it makes generated values that are missing or whose generator was changed, that
it brings the resources in line with the config, and that `--config` and
`--default-config` change which config the worktree uses.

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

#### Scenario: The config asks for a new resource
- **WHEN** a worktree is attached, a resource is added to the config in force, and
  `wtctl attach` is run in the worktree
- **THEN** the resource is ready, and every other one is as before

### Requirement: Missing vault values in attach
`attach` SHALL warn about each value of the vault that any namespace of the
config refers to and that is missing or cannot be decrypted, and SHALL name the
command that stores it. It SHALL succeed all the same, unless a resource needs
the value, and SHALL NOT ask for one. It SHALL do so also in a worktree that is
attached, where a value of the environment SHALL count.

#### Scenario: A new clone
- **WHEN** the config refers to `STRIPE_KEY`, nothing is stored, and
  `wtctl attach` is run
- **THEN** the worktree is attached
- **AND** a line on standard error names `wtctl vault set STRIPE_KEY`

#### Scenario: Nothing is missing
- **WHEN** the vault has every value that the config refers to, or the config
  refers to none, and `wtctl attach` is run
- **THEN** nothing is printed on standard error

#### Scenario: Only the environment has it
- **WHEN** the project has no `STRIPE_KEY`, the environment has one, and
  `wtctl attach` is run again in its worktree
- **THEN** nothing is printed on standard error

### Requirement: Warnings in the JSON of attach
In JSON, `data` of `wtctl attach` SHALL also hold `warnings`, a list of objects
with the strings `name`, the value of the vault that is missing or the resource
of which something was left behind, and `message`, sorted by name. It is empty
when there is nothing to warn about.

#### Scenario: A value of the vault is missing
- **WHEN** the config refers to `STRIPE_KEY` in two namespaces, nothing is stored,
  and `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`
