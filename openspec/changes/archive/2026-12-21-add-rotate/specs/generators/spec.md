# Spec Delta

## ADDED Requirements

### Requirement: The rotate command
`wtctl rotate` SHALL throw away every generated value of the current worktree's
environment, in every namespace, and SHALL make a new one for each that the
config in force asks for. It SHALL do so in any folder of the worktree, and
SHALL NOT ask for confirmation. It SHALL replace all of them or none.

#### Scenario: Every value
- **WHEN** an environment has a port for `api.PORT` and one for `web.PORT`, a
  program listens on each, and `wtctl rotate` is run in the folder of `web`
- **THEN** both variables have another port than before

#### Scenario: A variable that is no longer in the config
- **WHEN** an environment has a value for `web.OLD_PORT`, the config no longer
  has that variable, and `wtctl rotate` is run
- **THEN** the environment has no value for `web.OLD_PORT`

#### Scenario: Another worktree
- **WHEN** two worktrees are attached and `wtctl rotate` is run in one
- **THEN** the values of the other are the same as before

### Requirement: Rotating a part
`wtctl rotate --namespace <name>` SHALL do this for the values of one namespace,
and `wtctl rotate <variable> --namespace <name>` for one value. Neither SHALL
touch another value. The current folder SHALL NOT change what is rotated.

#### Scenario: One port
- **WHEN** a program listens on the port of `web.PORT`, and
  `wtctl rotate PORT --namespace web` is run in any folder of the worktree
- **THEN** `web.PORT` has another port than before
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

### Requirement: A variable without a namespace
`wtctl rotate <variable>` without `--namespace` SHALL fail with the error code
`usage` and SHALL NOT change a value, also in the folder of a namespace. The
message SHALL name the flag.

#### Scenario: In the folder of a namespace
- **WHEN** `wtctl rotate PORT` is run in the folder of `api`
- **THEN** the command fails with the error code `usage`
- **AND** every value is the same as before

### Requirement: An unknown namespace in rotate
When `--namespace` names a namespace that the config does not have and the
environment has no value for, `rotate` SHALL fail with the error code
`namespace_not_found`, and the message SHALL list the namespaces of the config.

#### Scenario: A misspelt namespace
- **WHEN** `wtctl rotate --namespace wbe` is run and there is no such namespace
- **THEN** the command fails with the error code `namespace_not_found`

#### Scenario: A namespace that was taken out
- **WHEN** an environment has a value for `web.PORT`, the config no longer has
  the namespace `web`, and `wtctl rotate --namespace web` is run
- **THEN** that value is removed

### Requirement: A name without a generated value
When the config has no generator for the variable and the environment has no value
for it, `rotate` SHALL fail with the error code `not_generated`. The message
SHALL say whether the variable has a fixed value or does not exist, and SHALL
list the variables of that namespace that can be rotated, if there are any.

#### Scenario: A variable with a text
- **WHEN** `LOG_LEVEL` of `web` is `debug`, `PORT` of `web` has a generator, and
  `wtctl rotate LOG_LEVEL --namespace web` is run
- **THEN** the command fails with the error code `not_generated`
- **AND** the message says that the value is fixed, and names `PORT`

#### Scenario: A misspelt name
- **WHEN** `wtctl rotate PROT --namespace web` is run and there is no such
  variable
- **THEN** the command fails with the error code `not_generated`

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
  `web.PORT`, and `wtctl rotate` is run
- **THEN** the command fails with the error code `no_free_port`
- **AND** every value is the same as before

### Requirement: What rotate needs
`rotate` SHALL need an attached worktree, the config and a server, and SHALL fail
without one of them with the same error codes as `env`.

#### Scenario: Not attached
- **WHEN** `wtctl rotate` is run in a worktree that is not attached
- **THEN** the command fails with the error code `not_attached`

### Requirement: The output of rotate
In JSON, `data` SHALL hold the string `environment`, and the lists `rotated` and
`removed` of objects with the strings `namespace` and `name`. The human form
SHALL name the same, and SHALL say that running programs keep the old values. It
SHALL NOT hold a value.

#### Scenario: A value is replaced and another removed
- **WHEN** `wtctl rotate --json` replaces `web.PORT` and removes `web.OLD_PORT`
- **THEN** `data.rotated` is `[{"namespace":"web","name":"PORT"}]`
- **AND** `data.removed` is `[{"namespace":"web","name":"OLD_PORT"}]`

#### Scenario: There is nothing to do
- **WHEN** `wtctl rotate --json` is run and neither the config nor the
  environment has a generated value
- **THEN** the command succeeds and both lists are empty

## MODIFIED Requirements

### Requirement: A generated value
Each environment SHALL have a value of its own for every variable that the
config gives a generator. Once made, the value SHALL stay the same until it is
rotated, its generator is changed or the environment is removed, also when the
server is started again, the worktree is moved, or it changes branch.

#### Scenario: Two worktrees
- **WHEN** the config holds `PORT: { generate: port }` and two worktrees are
  attached
- **THEN** `wtctl exec printenv PORT` prints a different number in each

#### Scenario: The server is started again
- **WHEN** an environment has a port and the server is stopped and started
- **THEN** `wtctl exec printenv PORT` prints the same number as before

#### Scenario: The same name in two namespaces
- **WHEN** the namespaces `api` and `web` each declare
  `PORT: { generate: port }`
- **THEN** the two have different ports in one environment
