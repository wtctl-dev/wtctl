# Spec Delta

## ADDED Requirements

### Requirement: The resources of a namespace
A namespace MAY hold `resources`, which declares resources by name. In a config that
describes one namespace, `resources` SHALL stand beside `variables`, and in `namespaces`
inside of the namespace. A resource SHALL belong to that namespace.

#### Scenario: One app
- **WHEN** the root config holds `namespace: root` and declares the resource `dev`
- **THEN** `dev` belongs to the root namespace

#### Scenario: The same in both forms
- **WHEN** one project declares the resource `dev` of `web` under `namespaces`, and
  another in the included config of `web`
- **THEN** both declare the same resource

#### Scenario: The same name in two namespaces
- **WHEN** `api` and `web` each declare a resource `dev`
- **THEN** the config is valid

### Requirement: The name of a resource
The name of a resource SHALL consist of lower-case letters, digits and hyphens, SHALL
start with a letter, and SHALL be at most 32 characters long.

#### Scenario: A name with a capital
- **WHEN** a resource is called `Dev`
- **THEN** the config is not valid

### Requirement: The kind of a resource
A resource SHALL have the setting `kind`, which names what it is. A config with a kind
that wtctl does not know SHALL NOT be valid, and the message SHALL list the kinds there
are.

#### Scenario: A misspelt kind
- **WHEN** a resource holds `kind: postgress`
- **THEN** the config is not valid
- **AND** the message names `postgress` and the kinds that wtctl knows

#### Scenario: No kind
- **WHEN** a resource has no `kind`
- **THEN** the config is not valid

### Requirement: The settings of a resource
All other settings of a resource SHALL be those of its kind. They MAY be texts, lists and
maps, and a text SHALL be taken as it is written, apart from references. A setting that the
kind does not have, or cannot use, SHALL make the config invalid for every command. The
problem SHALL name the file, the line and the setting.

#### Scenario: A setting is misspelt
- **WHEN** a resource of the root config holds `sever` in place of `server` on line 8, and
  `wtctl attach --json` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the problem has the `line` `8`, and its `key` ends with `sever`

#### Scenario: Two problems
- **WHEN** two resources each have a setting that their kind cannot use
- **THEN** `wtctl validate` reports both

### Requirement: References in the settings of a resource
A text in the settings of a resource MAY hold the same references as a variable. The
config SHALL be valid whether or not the shell and the vault have what they name. A value
of the vault that only a resource refers to SHALL count as one that the config refers to.

#### Scenario: A password of the vault
- **WHEN** only a resource holds `${vault.PG_ADMIN}`, and nothing is stored
- **THEN** `wtctl validate` succeeds
- **AND** `wtctl vault list` says that `PG_ADMIN` is missing

### Requirement: References to outputs
`${resource.name.OUTPUT}` SHALL refer to an output of a resource of the same namespace, and
`${namespace.resource.name.OUTPUT}` to one of the namespace with that name. Variables and
the settings of resources MAY hold them. Which outputs there are SHALL depend on the kind.

#### Scenario: A database of another namespace
- **WHEN** `worker` declares `DATABASE_URL: ${api.resource.dev.URL}`, and `api` declares
  the resource `dev`, whose kind has the output `URL`
- **THEN** the config is valid

#### Scenario: No output
- **WHEN** a variable holds `${resource.dev}`
- **THEN** the config is not valid

### Requirement: Resources in the schema
The schema SHALL describe `resources`, and for each kind its settings, each with what it
means and an example. It SHALL refuse a kind and a setting that wtctl does not know.

#### Scenario: A kind is looked up
- **WHEN** an agent reads the schema
- **THEN** it finds every kind that `wtctl validate` accepts, with its settings

## MODIFIED Requirements

### Requirement: A project with one app
A root config MAY hold `namespace`, `variables` and `resources`, without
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

### Requirement: The two forms are not mixed
`namespaces` together with `include`, `namespace`, `variables` or `resources`
at the top level of a root config SHALL NOT be valid. The message SHALL say
which setting does not belong there.

#### Scenario: Both are there
- **WHEN** the root config holds `include` and `namespaces`
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Variables beside namespaces
- **WHEN** the root config holds `namespaces`, and `variables` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

### Requirement: A name that is there twice
A config in which a setting, a namespace, a variable or a resource is written
twice in the same place SHALL NOT be valid.

#### Scenario: A variable is declared twice
- **WHEN** a namespace declares `LOG_LEVEL` twice
- **THEN** the config is not valid
- **AND** the message names the line of the second one

### Requirement: References
The text of a variable MAY hold references, any number of them and anywhere in
it. `${NAME}` SHALL refer to a variable of the same namespace,
`${namespace.NAME}` to one of the namespace with that name, `${environment.id}`
to the ID of the environment, `${shell.NAME}` to a variable of the shell, and
`${vault.NAME}` to a value of the vault. Apart from outputs of resources, every
other text between `${` and `}`, and a `${` without a `}`, SHALL make the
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

### Requirement: References to something that does not exist
A config SHALL NOT be valid when a variable or a resource refers to a
namespace, a variable or a resource that the config does not have, or to an
output that the kind of the resource does not have. The message SHALL name the
reference.

#### Scenario: A misspelt variable
- **WHEN** `web` holds `${api.PROT}` on line 12, `api` has no such variable, and
  `wtctl env --json` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the problem names `api.PROT`, and its `line` is `12`

#### Scenario: A variable that only the shell has
- **WHEN** a variable holds `${HOME}`, the namespace declares no `HOME`, and the
  shell has one
- **THEN** the config is not valid

#### Scenario: A misspelt output
- **WHEN** a variable holds `${resource.dev.ULR}`, and the kind of `dev` has the output
  `URL`
- **THEN** the config is not valid
- **AND** the message names `ULR` and the outputs there are

### Requirement: References in a circle
A config SHALL NOT be valid when a variable or a resource refers to itself,
directly or through others of both, in whichever namespaces and files they are.
The message SHALL name everything in the circle in order. This SHALL hold for
every command that needs the config.

#### Scenario: A circle through two namespaces
- **WHEN** `api.HOST` refers to `api.BASE_URL`, that to `web.API_URL`, and that
  to `api.HOST`, and `wtctl exec` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the three variables in this order

#### Scenario: A variable refers to itself
- **WHEN** `PORT` holds `${PORT}`
- **THEN** the config is not valid

#### Scenario: Two ways to the same variable
- **WHEN** `A` refers to `B` and `C`, and both refer to `D`
- **THEN** the config is valid

#### Scenario: A circle through a resource
- **WHEN** a setting of the resource `dev` holds `${DB_HOST}`, and the variable `DB_HOST`
  holds `${resource.dev.HOST}`
- **THEN** the config is not valid
- **AND** the message names both
