# Spec Delta

## MODIFIED Requirements

### Requirement: Namespaces
A project SHALL declare its namespaces in one of two forms, and SHALL have at
least one. Without the setting `include`, the root config SHALL hold them by
name as `namespaces`, each with its folder as `path` and, optionally, its
`variables`. With `include`, each namespace has a config of its own. A setting
for a variable outside a namespace SHALL NOT exist. An environment has every
namespace of the project.

#### Scenario: Two apps
- **WHEN** the config holds the namespaces `app` and `web`, each with a
  variable `LOG_LEVEL` of its own value
- **THEN** the config is valid
- **AND** each namespace has its own value

#### Scenario: No namespace
- **WHEN** a command that needs the config is run and the config has no
  `namespaces`, or an empty one, and no `include`
- **THEN** it fails with the error code `config_invalid`

#### Scenario: The same project in both forms
- **WHEN** one project declares the namespaces `app` in `.` and `web` in
  `apps/web` in the root config, and another declares the same ones with
  `include`
- **THEN** `wtctl validate --json` gives the same `data.namespaces` in both

## ADDED Requirements

### Requirement: Including configs
`include` SHALL be a list of folders, each relative to the root of the
worktree, under the same rules as `path`. It SHALL NOT hold the root or the
same folder twice. Each of the folders SHALL hold one config, under any name
that the root config can have.

#### Scenario: An app with its own config
- **WHEN** the root config includes `apps/web`, and `apps/web/wtctl.yaml` holds
  `namespace: web`
- **THEN** the project has the namespace `web` with the folder `apps/web`

#### Scenario: An included folder has no config
- **WHEN** the root config includes `apps/web`, which holds no config, and a
  command that needs the config is run
- **THEN** it fails with the error code `config_invalid`
- **AND** the message names `apps/web`

### Requirement: An included config
An included config SHALL describe one namespace, whose folder is the one it is
in. It SHALL hold the name of the namespace as `namespace`, and MAY hold its
`variables`. `project`, `base_branch`, `include`, `namespaces` and `path` SHALL
NOT be valid in it.

#### Scenario: A project ID in an included config
- **WHEN** an included config holds `project`
- **THEN** the config is not valid
- **AND** the message names that file and the line

### Requirement: A root config that includes others
With `include`, the root config MAY hold `namespace` and `variables` for an app
at the root of the repository. Its variables SHALL belong to that namespace
only. `variables` without `namespace` SHALL NOT be valid.

#### Scenario: An app at the root
- **WHEN** the root config holds `include`, `namespace: app` and a variable
- **THEN** the project has the namespace `app` with the folder `.`
- **AND** no other namespace has the variable

#### Scenario: No app at the root
- **WHEN** the root config holds `include` and no `namespace`
- **THEN** the config is valid

### Requirement: The two forms are not mixed
`namespaces` together with `include`, and `namespace` or `variables` at the top
level of a root config without `include`, SHALL NOT be valid. The message SHALL
say which setting does not belong there.

#### Scenario: Both are there
- **WHEN** the root config holds `include` and `namespaces`
- **THEN** the config is not valid
- **AND** the message names both settings

### Requirement: Names across files
Two configs of a project SHALL NOT declare the same namespace. The message
SHALL name both files.

#### Scenario: A copied config
- **WHEN** `apps/web` and `apps/admin` are included and both of their configs
  hold `namespace: web`
- **THEN** the config is not valid
- **AND** the message names both files

### Requirement: Validating every file
`wtctl validate` SHALL check the root config and every included one, wherever
in the worktree it is run. A problem in one file SHALL NOT keep the others from
being checked, except that nothing is included while the root config cannot be
understood.

#### Scenario: Problems in two files
- **WHEN** two included configs each break a rule and `wtctl validate --json`
  is run
- **THEN** `error.problems` holds a problem for each, with its own `file`

### Requirement: Validating the included folders
`wtctl validate` SHALL check the folders in `include` as it checks the `path` of
a namespace. It SHALL also fail when one of them is, or lies in, a git
repository of its own, such as a submodule, because a command that is run there
would not find the project. The message SHALL name that repository and
`namespaces`.

#### Scenario: An included submodule
- **WHEN** the root config includes `vendor/web`, `vendor` is a submodule, and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `vendor` and `namespaces`

#### Scenario: A submodule in the other form
- **WHEN** the root config holds a namespace under `namespaces` whose `path` is
  a submodule, and `wtctl validate` is run
- **THEN** the command succeeds
