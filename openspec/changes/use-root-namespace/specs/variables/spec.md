# Spec Delta

## ADDED Requirements

### Requirement: The root namespace
The root namespace SHALL be the one whose folder is `.`, whatever its name is. A
command that works on a namespace SHALL take the root namespace. The current
folder SHALL NOT change which one it takes.

#### Scenario: In the folder of another namespace
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl env` is
  run in `apps/web/src`
- **THEN** it prints the variables of `root`

#### Scenario: Another name
- **WHEN** the namespace with the folder `.` is called `shop`, and `wtctl env` is
  run
- **THEN** it prints the variables of `shop`

## MODIFIED Requirements

### Requirement: Naming a namespace
Such a command SHALL accept `--namespace <name>`, and SHALL then take that
namespace in place of the root one.

#### Scenario: The flag is given
- **WHEN** `wtctl env --namespace web` is run at the root of the worktree
- **THEN** it prints the variables of `web`

### Requirement: No such namespace
When `--namespace` is not given and the config has no root namespace, and when it
names one that the config does not have, the command SHALL fail with the error
code `namespace_not_found`. The message SHALL list the namespaces.

#### Scenario: Nothing is declared for the root
- **WHEN** the only namespace is `web` with the folder `apps/web`, and
  `wtctl env` is run in any folder of the worktree
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names `web` and `--namespace`

#### Scenario: A name that does not exist
- **WHEN** `wtctl env --namespace wbe` is run
- **THEN** the command fails with the error code `namespace_not_found`

### Requirement: The output of env
In JSON, `data` SHALL hold the strings `environment` and `namespace`, and
`variables`, a list of objects with the strings `name` and `value`, sorted by
name. In human form, each variable SHALL be printed as `NAME=value`, sorted by
name, with the value quoted for a POSIX shell when it needs to be. zsh SHALL
read the same value.

#### Scenario: JSON
- **WHEN** `web` declares `PORT: 3000` and `wtctl env --namespace web --json` is
  run
- **THEN** `data.namespace` is `web`
- **AND** `data.variables` is `[{"name":"PORT","value":"3000"}]`

#### Scenario: A value with a space
- **WHEN** a namespace declares `GREETING: it's me` and `wtctl env` prints its
  variables
- **THEN** a POSIX shell that evaluates the output has `GREETING` set to
  `it's me`

### Requirement: An app that the base branch does not have
When `--namespace` names a namespace that the config in force does not have, and
that config comes from a branch, the message SHALL name that branch and
`wtctl attach --config`.

#### Scenario: An app added on a feature branch
- **WHEN** a branch adds the namespace `api`, the base branch does not have it,
  and `wtctl env --namespace api` is run in a worktree of that branch
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names the base branch and `wtctl attach --config`

## REMOVED Requirements

### Requirement: The namespace of a folder
**Reason**: The same command did different things in different folders.
**Migration**: Name the namespace with `--namespace`.

### Requirement: A config that is not included
**Reason**: It kept a folder from selecting the wrong namespace, and no folder
selects one any more.
**Migration**: None.
