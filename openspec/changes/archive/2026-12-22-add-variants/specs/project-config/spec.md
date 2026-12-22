# Spec Delta

## ADDED Requirements

### Requirement: The variants of a namespace
A namespace MAY hold `variants`, settings by name. Each is a variant, and MAY hold `variables` and `env_files`,
with the same rules as those of the namespace, and nothing else. In a root config without `namespaces`,
`variants` SHALL belong to the namespace of the root, and SHALL NOT be valid without `namespace`.

#### Scenario: Other values for tests
- **WHEN** `web` has `variants: {test: {variables: {LOG_LEVEL: warn}, env_files: [.env.test]}}`
- **THEN** the config is valid

#### Scenario: The same in both forms
- **WHEN** one project declares `variants` for `web` under `namespaces`, and another in the included config of `web`
- **THEN** both have the same variants

#### Scenario: A resource in a variant
- **WHEN** a variant holds `resources`
- **THEN** the config is not valid

#### Scenario: No namespace at the root
- **WHEN** the root config holds `include` and `variants`, and no `namespace`
- **THEN** the config is not valid

### Requirement: The name of a variant
The name of a variant SHALL keep to the rules for the name of a namespace, and SHALL NOT be one that no namespace
can have.

#### Scenario: A name that a reference needs
- **WHEN** a variant is called `resource`
- **THEN** the config is not valid
- **AND** the message says that the name is kept

#### Scenario: Two apps with the same variant
- **WHEN** `api` and `web` each have a variant `test`
- **THEN** the config is valid

### Requirement: References to a variant
`${namespace.variant.NAME}` SHALL refer to a variable of that variant, also to one that the variant does not list.
Every text that can hold a reference MAY hold it. `${namespace.NAME}` SHALL refer to the default value, also in a
variant and also of its own namespace. `${NAME}` in the settings of a resource SHALL refer to the default value.

#### Scenario: The tests of one app need another app
- **WHEN** `web.test` declares `API_URL: http://localhost:${api.test.PORT}`, and `api` has the variant `test`
- **THEN** the config is valid

#### Scenario: A variable that the variant does not list
- **WHEN** a variable holds `${api.test.LOG_LEVEL}`, and only `api` itself lists `LOG_LEVEL`
- **THEN** the config is valid

#### Scenario: No such variant
- **WHEN** a variable holds `${api.tset.PORT}`, and `api` has no variant `tset`
- **THEN** the config is not valid
- **AND** the message names `api.tset.PORT`

### Requirement: A circle in a variant
A config SHALL NOT be valid when the references of a variant form a circle, also when those of the namespace do not.
A problem of the namespace itself SHALL NOT be reported again for each of its variants.

#### Scenario: Only the variant has the circle
- **WHEN** `web` declares `A: ${B}` and `B: 1`, and `web.test` declares `B: ${A}`
- **THEN** the config is not valid
- **AND** the message names `web.test.A` and `web.test.B`

#### Scenario: One mistake
- **WHEN** a variable of `web` refers to a variable that does not exist, and `web` has two variants that do not list it
- **THEN** there is one problem

## MODIFIED Requirements

### Requirement: The two forms are not mixed
`namespaces` together with `include`, `namespace`, `variables`, `env_files`,
`variants`, `resources` or `copy` at the top level of a root config SHALL NOT be
valid. The message SHALL say which setting does not belong there.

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

#### Scenario: Variants beside namespaces
- **WHEN** the root config holds `namespaces`, and `variants` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

### Requirement: A project with one app
A root config MAY hold `namespace`, `variables`, `env_files`, `variants`,
`resources` and `copy`, without `include` and without `namespaces`. The project SHALL then have that one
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

### Requirement: References
The text of a variable MAY hold references, any number of them and anywhere in
it. `${NAME}` SHALL refer to a variable of the same namespace,
`${namespace.NAME}` to one of the namespace with that name, `${environment.id}`
to the ID of the environment, `${shell.NAME}` to a variable of the shell, and
`${vault.NAME}` to a value of the vault. Apart from outputs of resources and
variables of variants, every other text between `${` and `}`, and a `${` without a `}`, SHALL make the
config invalid.

#### Scenario: A reference to another namespace
- **WHEN** `web` declares `API_URL: http://localhost:${api.PORT}` and `api`
  declares `PORT`
- **THEN** the config is valid

#### Scenario: A default as in a shell
- **WHEN** a variable holds `${PORT:-3000}`
- **THEN** the config is not valid

#### Scenario: No end
- **WHEN** a variable holds `http://${HOST`
- **THEN** the config is not valid

### Requirement: One env file for one namespace
A config SHALL NOT be valid when `env_files` names the same file twice, in one namespace or in two, or in
a variant. Paths that differ only in case SHALL count as the same file, on every system. The message SHALL name the
file, and both namespaces or variants.

#### Scenario: A namespace above
- **WHEN** the root namespace has `env_files: [apps/web/.env]`, and `web` in `apps/web` has `env_files: [./.env]`
- **THEN** the config is not valid
- **AND** the message names `apps/web/.env`, `root` and `web`

#### Scenario: Another case
- **WHEN** a namespace has `env_files: [.env, .ENV]`
- **THEN** the config is not valid

#### Scenario: A variant and its namespace
- **WHEN** `web` and its variant `test` both have `env_files: [.env]`
- **THEN** the config is not valid
- **AND** the message names `web` and `web.test`
