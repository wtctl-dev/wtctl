# Spec Delta

## ADDED Requirements

### Requirement: A generated value of a variant
A variable to which a variant gives a generator SHALL have a value of its own, apart from the default one. When a
variant does not list a variable, and its namespace gives that one a generator, both SHALL have the same value.
`attach`, `env`, `exec` and `shell` SHALL make the values of every variant, whichever one they use.

#### Scenario: A second port
- **WHEN** `web` and its variant `test` each declare `PORT: { generate: port }`
- **THEN** the two have different ports in one environment

#### Scenario: One port for both
- **WHEN** only `web` declares `PORT: { generate: port }`
- **THEN** `PORT` is the same with and without `--variant test`

#### Scenario: The variant is taken out and put back
- **WHEN** `test` has a port, is taken out of the config, `wtctl env` is run, and `test` is put back
- **THEN** it has the same port as before

### Requirement: Rotating a namespace with variants
Whatever `rotate` is told to replace, it SHALL replace in the default values and in every variant. It SHALL NOT have a
flag for a variant.

#### Scenario: A namespace
- **WHEN** a program listens on the port of `web.PORT` and one on that of `web.test.PORT`, and
  `wtctl rotate --namespace web` is run
- **THEN** both variables have another port than before

#### Scenario: One variable
- **WHEN** the same ports are in use, and `wtctl rotate PORT --namespace web` is run
- **THEN** both variables have another port than before
- **AND** every other value is the same as before

#### Scenario: Only the variant has a generator
- **WHEN** `web` declares `PORT: 3000`, `test` declares `PORT: { generate: port }`, and
  `wtctl rotate PORT --namespace web` is run
- **THEN** the command succeeds, and replaces the port of `web.test.PORT`

#### Scenario: A variant that was taken out
- **WHEN** an environment has a value for `web.test.PORT`, the config no longer has the variant `test`, and
  `wtctl rotate --namespace web` is run
- **THEN** that value is removed

#### Scenario: There is no flag
- **WHEN** `wtctl rotate --variant test` is run
- **THEN** the command fails with the error code `usage`

## MODIFIED Requirements

### Requirement: Rotating a part
`wtctl rotate --namespace <name>` SHALL do this for the values of another
namespace, those of its resources included. `wtctl rotate <variable>` SHALL do
it for one variable of the root namespace, and with `--namespace <name>` for one
of that namespace. None of them SHALL touch another value.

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

### Requirement: A name without a generated value
When the config has no generator for the variable, in the namespace and in its
variants, and the environment has no value for it, `rotate` SHALL fail with the error code `not_generated`. The message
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

### Requirement: The output of rotate
In JSON, `data` SHALL hold the string `environment`, and the lists `rotated`
and `removed` of objects with the strings `namespace` and `name`, and with
`variant`, a string or `null` for a default value. `renewed` SHALL be a list of
objects with `namespace` and `name` for the resources that have a new value. The human
form SHALL name the same, and SHALL say that running programs keep the old
values. It SHALL NOT hold a value.

#### Scenario: A value is replaced and another removed
- **WHEN** `wtctl rotate --namespace web --json` replaces `web.PORT` and removes
  `web.OLD_PORT`
- **THEN** `data.rotated` is `[{"namespace":"web","variant":null,"name":"PORT"}]`
- **AND** `data.removed` is `[{"namespace":"web","variant":null,"name":"OLD_PORT"}]`

#### Scenario: There is nothing to do
- **WHEN** `wtctl rotate --all --json` is run and neither the config nor the
  environment has a generated value
- **THEN** the command succeeds and both lists are empty

#### Scenario: A resource is renewed
- **WHEN** `wtctl rotate --json` replaces the password of the resource `dev` of `root`
- **THEN** `data.renewed` is `[{"namespace":"root","name":"dev"}]`
- **AND** `data.rotated` holds nothing for `dev`
