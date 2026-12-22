# Spec Delta

## ADDED Requirements

### Requirement: The env files of a namespace
A namespace MAY hold `env_files`, a list of texts. Each SHALL be the path of a file, relative to the folder of
the namespace, with `/` between its parts. References SHALL NOT exist in it. In a root config without
`namespaces`, `env_files` SHALL belong to the namespace of the root, and SHALL NOT be valid without `namespace`.

#### Scenario: A file in the folder of an app
- **WHEN** `web` in `apps/web` has `env_files: [.env.local]`
- **THEN** it names `apps/web/.env.local`

#### Scenario: The same in both forms
- **WHEN** one project declares `env_files: [.env]` for `web` under `namespaces`, and another in the included
  config of `web`
- **THEN** both name the same file

#### Scenario: No namespace at the root
- **WHEN** the root config holds `include` and `env_files`, and no `namespace`
- **THEN** the config is not valid

### Requirement: An env file wtctl cannot use
A config SHALL NOT be valid when a path of `env_files` is empty, is absolute, names the folder of the namespace
itself, has `..`, `.git` or `.wtctl` as a part, or holds a line break or a NUL character. The message SHALL say
what is wrong with it.

#### Scenario: A file outside the folder
- **WHEN** `web` has `env_files: [../../.env]`
- **THEN** the config is not valid

#### Scenario: A file of git
- **WHEN** the root namespace has `env_files: [.git/config]`
- **THEN** the config is not valid

#### Scenario: A single text
- **WHEN** a namespace has `env_files: .env`
- **THEN** the config is not valid
- **AND** the message says that it must be a list

### Requirement: One env file for one namespace
A config SHALL NOT be valid when `env_files` names the same file twice, in one namespace or in two. The message
SHALL name the file and both namespaces.

#### Scenario: A namespace above
- **WHEN** the root namespace has `env_files: [apps/web/.env]`, and `web` in `apps/web` has `env_files: [./.env]`
- **THEN** the config is not valid
- **AND** the message names `apps/web/.env`, `root` and `web`

## MODIFIED Requirements

### Requirement: The two forms are not mixed
`namespaces` together with `include`, `namespace`, `variables`, `env_files`,
`resources` or `copy` at the top level of a root config SHALL NOT be valid. The
message SHALL say which setting does not belong there.

#### Scenario: Both are there
- **WHEN** the root config holds `include` and `namespaces`
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Variables beside namespaces
- **WHEN** the root config holds `namespaces`, and `variables` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: A copy list beside namespaces
- **WHEN** the root config holds `namespaces`, and `copy` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Env files beside namespaces
- **WHEN** the root config holds `namespaces`, and `env_files` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

### Requirement: A project with one app
A root config MAY hold `namespace`, `variables`, `env_files`, `resources` and
`copy`, without `include` and without `namespaces`. The project SHALL then have that one
namespace, whose folder is `.`.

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

### Requirement: What is left to validate
Where the schema accepts a config that `wtctl validate` refuses, the reason SHALL
be one of these: a name, a folder or a file that is there twice, a text that is not YAML
or how a number is written, a text with references or a NUL character, or
something outside the file, such as where it is and which folders there are. The
schema SHALL say that `wtctl validate` checks the rest.

#### Scenario: A reference to nothing
- **WHEN** a variable holds `${api.PROT}` and `api` has no such variable
- **THEN** the schema accepts the config
- **AND** `wtctl validate` refuses it

#### Scenario: An included config at the root
- **WHEN** the config at the root of the worktree holds only `namespace: web`
- **THEN** the schema accepts it, as an included config
- **AND** `wtctl validate` refuses it, because it has no `project`
