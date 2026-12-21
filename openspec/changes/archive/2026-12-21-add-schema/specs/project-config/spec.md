# Spec Delta

## ADDED Requirements

### Requirement: The schema command
`wtctl schema` SHALL print the JSON Schema of the config that belongs to the
installed version. It SHALL need neither a repository, nor a config, nor a
server, and SHALL change nothing.

#### Scenario: Outside a repository
- **WHEN** `wtctl schema` is run in a folder that is in no git repository, and no
  server is running
- **THEN** the command succeeds
- **AND** no server was started

### Requirement: The output of schema
In human form, standard output SHALL hold the schema and nothing else, so that it
can be written to a file as it is. In JSON, `data` SHALL hold the same schema as
the object `schema`.

#### Scenario: Into a file
- **WHEN** `wtctl schema > wtctl.schema.json` is run
- **THEN** the file is a valid JSON Schema

#### Scenario: Both forms
- **WHEN** `wtctl schema` and `wtctl schema --json` are run
- **THEN** `data.schema` of the second is the same value as the output of the
  first

### Requirement: What the schema describes
One schema SHALL describe the root config in both of its forms and an included
config. It SHALL describe every setting that wtctl knows, the kinds of generators
and their options included, each with what it means and at least one example. It
SHALL hold a whole config of each of the three as an example.

#### Scenario: A setting is looked up
- **WHEN** an agent reads `base_branch` in the schema
- **THEN** it finds what the setting means and an example

#### Scenario: An example is used
- **WHEN** the example of a root config with `namespaces` is written to
  `wtctl.yaml`, its folders exist, and `wtctl validate` is run
- **THEN** the command succeeds

### Requirement: The schema accepts what validate accepts
The schema SHALL accept every config that `wtctl validate` accepts, as far as the
config can be written as JSON.

#### Scenario: A new config
- **WHEN** the config that `wtctl init` created is checked with the schema
- **THEN** it is accepted

#### Scenario: A value that is not a text
- **WHEN** a config that holds `VERSION: 1.10` and `base_branch: 2.0` is checked
  with the schema
- **THEN** it is accepted

### Requirement: What the schema refuses
The schema SHALL refuse a config with a setting, a kind of generator, an option
or a range that wtctl does not know, without a setting that has to be there, with
one that does not belong to its form, with a value of the wrong kind, or with a
name or a folder that a namespace or a variable cannot have.

#### Scenario: A setting is misspelt
- **WHEN** a namespace holds `varaibles` in place of `variables`
- **THEN** the schema refuses the config

#### Scenario: The two forms are mixed
- **WHEN** a root config holds `include` and `namespaces`
- **THEN** the schema refuses it

#### Scenario: An option of another kind
- **WHEN** a variable holds `{ generate: port, length: 8 }`
- **THEN** the schema refuses the config

### Requirement: What is left to validate
Where the schema accepts a config that `wtctl validate` refuses, the reason SHALL
be one of these: a name or a folder that is there twice, a text that is not YAML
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
