# Spec Delta

## ADDED Requirements

### Requirement: A project with one app
A root config MAY hold `namespace`, and `variables`, without `include` and without
`namespaces`. The project SHALL then have that one namespace, whose folder is `.`.

#### Scenario: The only app
- **WHEN** the root config holds `project`, `namespace: root` and a variable
  `LOG_LEVEL`, and `wtctl env` is run in an attached worktree
- **THEN** it prints `LOG_LEVEL`

#### Scenario: The same as with namespaces
- **WHEN** one config holds `namespace: root`, and another holds the namespace
  `root` with the `path` `.` under `namespaces`
- **THEN** `wtctl validate --json` gives the same `data.namespaces` in both

#### Scenario: A second app is added
- **WHEN** `include: [apps/web]` is added to such a config, and
  `apps/web/wtctl.yaml` holds `namespace: web`
- **THEN** the project has both namespaces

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
- **AND** it holds the settings `project`, `base_branch` and `namespace`
- **AND** no other file was created or changed

#### Scenario: The new config is valid
- **WHEN** `wtctl init` has created a config and `wtctl validate` is run
- **THEN** the command succeeds

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: Namespaces
A project SHALL declare its namespaces in one of two forms, and SHALL have at
least one. With the setting `namespaces`, the root config SHALL hold them all by
name, each with its folder as `path` and, optionally, its `variables`. Without it,
each config SHALL describe the one namespace in its folder, and the root config
SHALL name the other folders as `include`. A setting for a variable outside a
namespace SHALL NOT exist. An environment has every namespace of the project.

#### Scenario: Two apps
- **WHEN** the config holds the namespaces `app` and `web`, each with a
  variable `LOG_LEVEL` of its own value
- **THEN** the config is valid
- **AND** each namespace has its own value

#### Scenario: No namespace
- **WHEN** a command that needs the config is run and the config has no
  `namespace`, no folder in `include`, and no `namespaces` or an empty one
- **THEN** it fails with the error code `config_invalid`

#### Scenario: The same project in both forms
- **WHEN** one project declares the namespaces `app` in `.` and `web` in
  `apps/web` in the root config, and another declares the same ones with
  `include`
- **THEN** `wtctl validate --json` gives the same `data.namespaces` in both

### Requirement: The two forms are not mixed
`namespaces` together with `include`, `namespace` or `variables` at the top level
of a root config SHALL NOT be valid. The message SHALL say which setting does not
belong there.

#### Scenario: Both are there
- **WHEN** the root config holds `include` and `namespaces`
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Variables beside namespaces
- **WHEN** the root config holds `namespaces`, and `variables` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings
