# Spec Delta

## ADDED Requirements

### Requirement: The copy list of a namespace
A namespace MAY hold `copy`, a list of texts. Each SHALL be one pattern with the syntax of a line
in `.gitignore`, and SHALL mean what it would mean in a `.gitignore` in the folder of the
namespace, apart from what is inside a folder that git ignores as a whole. So it cannot select anything outside that folder. References SHALL NOT exist in it. In
a root config without `namespaces`, `copy` SHALL belong to the namespace of the root, and SHALL NOT
be valid without `namespace`.

#### Scenario: A pattern in a namespace
- **WHEN** `web` in `apps/web` has `copy: [dist/, /.env]`
- **THEN** it selects `apps/web/dist`, `apps/web/lib/dist` and `apps/web/.env`
- **AND** it selects neither `dist` nor `apps/web/lib/.env`

#### Scenario: The same in both forms
- **WHEN** one project declares `copy: [dist/]` for `web` under `namespaces`, and another in the
  included config of `web`
- **THEN** both select the same

#### Scenario: One line for every app
- **WHEN** the root namespace has `copy: ["**/node_modules/"]`
- **THEN** it selects `node_modules` and `apps/web/node_modules`

#### Scenario: No namespace at the root
- **WHEN** the root config holds `include` and `copy`, and no `namespace`
- **THEN** the config is not valid

### Requirement: A pattern wtctl cannot use
A config SHALL NOT be valid when a pattern of `copy` is empty or a comment, is only `!` or `/`, has
`..` as a part, or holds a line break or a NUL character. The message SHALL say what is wrong with
it.

#### Scenario: A folder above
- **WHEN** `web` has `copy: [../../.env]`
- **THEN** the config is not valid
- **AND** the message says that a namespace above has to copy it

#### Scenario: A comment
- **WHEN** `copy` holds `"# caches"`
- **THEN** the config is not valid

#### Scenario: A single text
- **WHEN** a namespace has `copy: .env`
- **THEN** the config is not valid

## MODIFIED Requirements

### Requirement: The two forms are not mixed
`namespaces` together with `include`, `namespace`, `variables`, `resources` or
`copy` at the top level of a root config SHALL NOT be valid. The message SHALL
say which setting does not belong there.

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

### Requirement: A project with one app
A root config MAY hold `namespace`, `variables`, `resources` and `copy`, without
`include` and without `namespaces`. The project SHALL then have that one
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
