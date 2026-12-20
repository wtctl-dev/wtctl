# Spec Delta

## ADDED Requirements

### Requirement: Rotating everything
`wtctl rotate --all` SHALL rotate the values of every namespace, also of those
that the config no longer has, and SHALL NOT need a root namespace. Together with
a variable or with `--namespace`, it SHALL fail with the error code `usage`.

#### Scenario: Every value
- **WHEN** an environment has a port for `root.PORT` and one for `web.PORT`, a
  program listens on each, and `wtctl rotate --all` is run
- **THEN** both variables have another port than before

#### Scenario: A namespace that was taken out
- **WHEN** an environment has a value for `web.PORT`, the config no longer has
  the namespace `web`, and `wtctl rotate --all` is run
- **THEN** that value is removed

#### Scenario: Flags that do not go together
- **WHEN** `wtctl rotate --all --namespace web` is run
- **THEN** the command fails with the error code `usage`
- **AND** every value is the same as before

## MODIFIED Requirements

### Requirement: The rotate command
`wtctl rotate` SHALL throw away every generated value that the current worktree's
environment has for the root namespace, and SHALL make a new one for each that
the config in force asks for there. It SHALL do so in any folder of the worktree,
and SHALL NOT ask for confirmation. It SHALL replace all of them or none.

#### Scenario: The root namespace
- **WHEN** an environment has a port for `root.PORT` and one for `web.PORT`, a
  program listens on each, and `wtctl rotate` is run in the folder of `web`
- **THEN** `root.PORT` has another port than before
- **AND** `web.PORT` is the same as before

#### Scenario: A variable that is no longer in the config
- **WHEN** an environment has a value for `root.OLD_PORT`, the config no longer
  has that variable, and `wtctl rotate` is run
- **THEN** the environment has no value for `root.OLD_PORT`

#### Scenario: Another worktree
- **WHEN** two worktrees are attached and `wtctl rotate --all` is run in one
- **THEN** the values of the other are the same as before

### Requirement: Rotating a part
`wtctl rotate --namespace <name>` SHALL do this for the values of another
namespace. `wtctl rotate <variable>` SHALL do it for one value of the root
namespace, and with `--namespace <name>` for one of that namespace. None of them
SHALL touch another value.

#### Scenario: One port
- **WHEN** a program listens on the port of `web.PORT`, and
  `wtctl rotate PORT --namespace web` is run in any folder of the worktree
- **THEN** `web.PORT` has another port than before
- **AND** every other value is the same as before

#### Scenario: One port of the root namespace
- **WHEN** a program listens on the port of `root.PORT`, and `wtctl rotate PORT`
  is run in the folder of `web`
- **THEN** `root.PORT` has another port than before
- **AND** every other value is the same as before

#### Scenario: One namespace
- **WHEN** a program listens on each port of `api` and `web`, and
  `wtctl rotate --namespace web` is run in the folder of `api`
- **THEN** every port of `web` is another one than before
- **AND** every port of `api` is the same as before

#### Scenario: One that is left behind
- **WHEN** an environment has a value for `web.OLD_PORT`, the config no longer
  has that variable, and `wtctl rotate OLD_PORT --namespace web` is run
- **THEN** that value is removed, and every other one is the same as before

### Requirement: An unknown namespace in rotate
When `--namespace` names a namespace that the config does not have and the
environment has no value for, `rotate` SHALL fail with the error code
`namespace_not_found`, and the message SHALL list the namespaces of the config.
So SHALL it without `--namespace` and `--all` when the config has no root
namespace.

#### Scenario: A misspelt namespace
- **WHEN** `wtctl rotate --namespace wbe` is run and there is no such namespace
- **THEN** the command fails with the error code `namespace_not_found`

#### Scenario: A namespace that was taken out
- **WHEN** an environment has a value for `web.PORT`, the config no longer has
  the namespace `web`, and `wtctl rotate --namespace web` is run
- **THEN** that value is removed

#### Scenario: No root namespace
- **WHEN** the only namespace is `web` with the folder `apps/web`, and
  `wtctl rotate` is run
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** every value is the same as before

### Requirement: A rotated port
`rotate` SHALL give the port back and choose one as for a variable that has none.
The new port MAY be the same as the old one, unless a program is using it.

#### Scenario: Another program took the port
- **WHEN** a program listens on the port of `web.PORT` and
  `wtctl rotate PORT --namespace web` is run
- **THEN** `web.PORT` has another port than before

#### Scenario: The last free port
- **WHEN** every other port is taken, no program uses the port of `web.PORT`, and
  `wtctl rotate PORT --namespace web` is run
- **THEN** the command succeeds and `web.PORT` has the same port as before

#### Scenario: No port is free
- **WHEN** every other port is taken, a program listens on the port of
  `web.PORT`, and `wtctl rotate --all` is run
- **THEN** the command fails with the error code `no_free_port`
- **AND** every value is the same as before

### Requirement: The output of rotate
In JSON, `data` SHALL hold the string `environment`, and the lists `rotated` and
`removed` of objects with the strings `namespace` and `name`. The human form
SHALL name the same, and SHALL say that running programs keep the old values. It
SHALL NOT hold a value.

#### Scenario: A value is replaced and another removed
- **WHEN** `wtctl rotate --namespace web --json` replaces `web.PORT` and removes
  `web.OLD_PORT`
- **THEN** `data.rotated` is `[{"namespace":"web","name":"PORT"}]`
- **AND** `data.removed` is `[{"namespace":"web","name":"OLD_PORT"}]`

#### Scenario: There is nothing to do
- **WHEN** `wtctl rotate --all --json` is run and neither the config nor the
  environment has a generated value
- **THEN** the command succeeds and both lists are empty

## REMOVED Requirements

### Requirement: A variable without a namespace
**Reason**: It is now one of the root namespace.
**Migration**: None.
