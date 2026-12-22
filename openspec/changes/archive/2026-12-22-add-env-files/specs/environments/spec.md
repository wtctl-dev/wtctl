# Spec Delta

## MODIFIED Requirements

### Requirement: Attaching again
In a worktree that is attached, `attach` SHALL keep the environment, with and
without `--override`, and SHALL report it. It SHALL change nothing, except that
it makes generated values that are missing or whose generator was changed, that
it brings the resources in line with the config, that it copies what the `copy`
of a namespace selects and the worktree does not have, that it writes env files,
and that `--config` and `--default-config` change which config is used.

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

### Requirement: Attach that fails at a resource
When `attach` fails after it has recorded a resource, or when an env file cannot be written, the
worktree SHALL be attached, and the next `attach` SHALL go on in the same environment. When it
fails before, a worktree that was
not attached SHALL stay so, and the server SHALL have no new environment.

#### Scenario: A resource cannot be created
- **WHEN** `wtctl attach` is run in a worktree that is not attached, and the only resource
  cannot be created
- **THEN** the command fails with the error code `resource_failed`
- **AND** `wtctl status` says that the worktree is attached and the resource unfinished

#### Scenario: The check fails
- **WHEN** the same is run, and the program that the resource needs is missing
- **THEN** the worktree is not attached

#### Scenario: An env file cannot be written
- **WHEN** the config has no resource, an env file cannot be written, and `wtctl attach` is run in a
  worktree that is not attached
- **THEN** the command fails with the error code `environment_file_failed`
- **AND** the worktree is attached, and the next `wtctl attach` keeps its environment

### Requirement: Warnings in the JSON of attach
In JSON, `data` of `wtctl attach` SHALL also hold `warnings`, a list of objects
with the strings `name` and `message`, sorted by name. `name` is the value of
the vault that is missing, the resource of which something was left behind, the
path that could not be copied, `copy` when it is about all copies, the variable
with its namespace that is not in an env file, or the path of an env file that
git does not ignore. It is empty when there is nothing to warn about.

#### Scenario: A value of the vault is missing
- **WHEN** the config refers to `STRIPE_KEY` in two namespaces, nothing is stored,
  and `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`

#### Scenario: Something cannot be copied
- **WHEN** `apps/web/dist` cannot be copied, and `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `apps/web/dist`

#### Scenario: An env file that git does not ignore
- **WHEN** `web` in `apps/web` has `env_files: [.env]`, git does not ignore the file, and
  `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `apps/web/.env`
