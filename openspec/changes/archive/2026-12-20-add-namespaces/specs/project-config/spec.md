# Spec Delta

## MODIFIED Requirements

### Requirement: The init command
`wtctl init` SHALL create the project config `wtctl.yaml` at the root of the
worktree, with a project ID, a base branch and one namespace, and a comment
that explains each. The namespace SHALL be called `app`, SHALL have the root of
the repository as its folder, and SHALL have no variables. `init` SHALL work
without a server, and SHALL change nothing else in the repository.

#### Scenario: A project without a config
- **WHEN** `wtctl init` is run in a worktree that has no config
- **THEN** `wtctl.yaml` exists at the root of the worktree
- **AND** it holds the settings `project`, `base_branch` and `namespaces`
- **AND** no other file was created or changed

#### Scenario: The new config is valid
- **WHEN** `wtctl init` has created a config and `wtctl validate` is run
- **THEN** the command succeeds

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: A config wtctl cannot use
A command that needs the config SHALL fail with the error code
`config_invalid` when the file cannot be understood, when `project` is missing
or is not a project ID, when `base_branch` is there and is not the name of a
branch, such as a list or nothing, when a rule for namespaces or variables is
broken, when the file is `wtctl.toml`, which is not supported yet, and when the
folder holds more than one config. The message SHALL name the file, or each of
the files.

#### Scenario: The file is not YAML
- **WHEN** `wtctl attach` is run and `wtctl.yaml` cannot be understood
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the file and the line

#### Scenario: The project ID is missing
- **WHEN** `wtctl attach` is run and `wtctl.yaml` has no `project`
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: There are two configs
- **WHEN** `wtctl attach` is run in a worktree that has `wtctl.yaml` and
  `wtctl.yml`
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names both files

#### Scenario: The base branch has no name
- **WHEN** `wtctl attach` is run and the config holds `base_branch:` with
  nothing after it
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: A namespace breaks a rule
- **WHEN** `wtctl attach` is run and a namespace in the config has no `path`
- **THEN** the command fails with the error code `config_invalid`
- **AND** the worktree is not attached

## ADDED Requirements

### Requirement: Namespaces
The setting `namespaces` SHALL hold the namespaces of the project by name, at
least one. A namespace SHALL hold its folder as `path`, and MAY hold
`variables`. A setting for a variable outside a namespace SHALL NOT exist. An
environment has every namespace of the config.

#### Scenario: Two apps
- **WHEN** the config holds the namespaces `app` and `web`, each with a
  variable `LOG_LEVEL` of its own value
- **THEN** the config is valid
- **AND** each namespace has its own value

#### Scenario: No namespace
- **WHEN** a command that needs the config is run and the config has no
  `namespaces`, or an empty one
- **THEN** it fails with the error code `config_invalid`

### Requirement: The name of a namespace
The name of a namespace SHALL consist of lower-case letters, digits and
hyphens, SHALL start with a letter, and SHALL be at most 32 characters long.

#### Scenario: A name with a capital
- **WHEN** a namespace is called `Web`
- **THEN** the config is not valid

### Requirement: The folder of a namespace
`path` SHALL be the folder of the namespace, relative to the root of the
worktree, with `/` between its parts. `.` is the root. It SHALL NOT be absolute
or hold `..`. Two namespaces SHALL NOT have the same folder. One MAY be inside
that of another.

#### Scenario: A folder outside the worktree
- **WHEN** the `path` of a namespace is `../other`
- **THEN** the config is not valid

#### Scenario: The same folder twice
- **WHEN** one namespace has the `path` `apps/web` and another has
  `./apps/web/`
- **THEN** the config is not valid

#### Scenario: A folder that this branch does not have
- **WHEN** the folder of a namespace does not exist in the worktree and a
  command other than `validate` is run
- **THEN** the command does not fail because of it

### Requirement: The variables of a namespace
`variables` SHALL hold values by name. A name SHALL consist of letters, digits
and underscores, SHALL NOT start with a digit, and SHALL NOT start with
`WTCTL_`, which is kept for wtctl. A value SHALL be a single text, number or
boolean. Its text SHALL be taken as it is written. A variable without a value
SHALL be an error, and `""` is the empty value. So SHALL a value that holds a
NUL character, because no environment variable can hold one.

#### Scenario: A number keeps its form
- **WHEN** the config holds `VERSION: 1.10`
- **THEN** the value of `VERSION` is `1.10`

#### Scenario: A hash that looks like a number
- **WHEN** the config holds `COMMIT: 1234e567`
- **THEN** the value of `COMMIT` is `1234e567`

#### Scenario: A NUL character
- **WHEN** the config holds `A: "a\0b"`
- **THEN** the config is not valid

#### Scenario: No value
- **WHEN** the config holds `TOKEN:` with nothing after it
- **THEN** the config is not valid

#### Scenario: A list
- **WHEN** the value of a variable is a list
- **THEN** the config is not valid

### Requirement: A name that is there twice
A config in which a setting, a namespace or a variable is written twice in the
same place SHALL NOT be valid.

#### Scenario: A variable is declared twice
- **WHEN** a namespace declares `LOG_LEVEL` twice
- **THEN** the config is not valid
- **AND** the message names the line of the second one

### Requirement: Settings wtctl does not know
A command other than `validate` SHALL ignore a setting it does not know,
because a branch can hold a config for another version of wtctl. `validate`
SHALL report it as a problem.

#### Scenario: A setting is misspelt
- **WHEN** a namespace holds `varaibles` in place of `variables`
- **THEN** `wtctl validate` fails and names `varaibles`
- **AND** `wtctl env` succeeds

### Requirement: The validate command
`wtctl validate` SHALL check the project config in the current worktree, and
change nothing. It SHALL fail with the error code `config_invalid` when the
config breaks a rule, holds a setting wtctl does not know, or names a folder
that does not exist. A folder whose name differs in upper and lower case SHALL
count as one that does not exist, on every file system. `validate` SHALL need
neither a server nor an environment.

#### Scenario: A valid config
- **WHEN** `wtctl validate` is run in a worktree with a valid config, without
  a server and without an environment
- **THEN** the command succeeds

#### Scenario: A folder does not exist
- **WHEN** the `path` of a namespace names a folder that is not there and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: A folder in another case
- **WHEN** the `path` of a namespace is `apps/Web`, the folder is called
  `apps/web`, and `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `apps/web`

### Requirement: A folder behind a symbolic link
`wtctl validate` SHALL fail with the error code `config_invalid` when the folder
of a namespace is a symbolic link or lies behind one, because a command that is
run in it would not find its namespace. The message SHALL name the real folder
when that is in the worktree.

#### Scenario: A symbolic link
- **WHEN** the `path` of a namespace is `web`, which is a symbolic link to
  `apps/web`, and `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `apps/web`

### Requirement: Every problem at once
`validate` SHALL report every problem it finds. When a file is not YAML, when a
name is there twice or when a setting is of the wrong kind, such as a text in
place of a list, it MAY report that problem alone.

#### Scenario: Two problems
- **WHEN** the config holds a namespace `Web` and a variable `1ST`, and
  `wtctl validate` is run
- **THEN** both are reported

### Requirement: The form of a problem
In JSON, a failure with the code `config_invalid` SHALL hold `problems` in
`error`, a list of objects with `file`, `line`, `key` and `message`. `key` is
the setting with those it is in, joined by dots. `line` and `key` are `null`
when the problem has none. In human form, each problem SHALL be on a line of
its own that holds the same four, with a control character, such as a line
break in a key, written as an escape.

#### Scenario: A problem in a namespace
- **WHEN** the namespace `web` has an absolute `path` on line 9 and
  `wtctl validate --json` is run
- **THEN** `error.problems` holds one object whose `line` is `9` and whose
  `key` is `namespaces.web.path`

#### Scenario: Two configs
- **WHEN** the root of the worktree holds two configs and
  `wtctl validate --json` is run
- **THEN** `error.problems` holds an object whose `line` is `null`

### Requirement: The output of validate
When the config is valid, `data` SHALL hold its path as the string `config`,
and `namespaces`, a list of objects with the strings `name` and `path`, sorted
by name. The human form SHALL say the same.

#### Scenario: A config with one namespace
- **WHEN** `wtctl validate --json` is run on a config that `wtctl init` created
- **THEN** `data.namespaces` is `[{"name":"app","path":"."}]`
