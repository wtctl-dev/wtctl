# Spec Delta

## ADDED Requirements

### Requirement: A value that a resource uses
`env`, `exec` and `shell` SHALL NOT replace a generated value that belongs to a resource or
that a resource uses. When its generator was changed, they SHALL give the old value. When it
cannot be decrypted, they SHALL treat it as a missing value of the vault, and the warning
SHALL name `wtctl attach`. `attach` SHALL replace it in both cases.

#### Scenario: The generator is changed
- **WHEN** a resource uses `PG_KEY`, `length: 64` is added to that variable, and `wtctl env` is
  run before and after `wtctl attach`
- **THEN** the first output holds the old value, and the second a new one of 64 characters
- **AND** the resource has the new one

#### Scenario: The key of the vault was lost
- **WHEN** a resource uses the secret text `PG_KEY`, the server is started without its key, and
  `wtctl exec` runs a program
- **THEN** the program has no `PG_KEY`
- **AND** a line on standard error names `PG_KEY` and `wtctl attach`

#### Scenario: It is no longer in the config
- **WHEN** a resource uses `PG_KEY`, both are taken out of the config, and `wtctl rotate` is run
  before `wtctl attach`
- **THEN** the environment still has the value of `PG_KEY`

## MODIFIED Requirements

### Requirement: A generated value
Each environment SHALL have a value of its own for every variable that the
config gives a generator. Once made, the value SHALL stay the same until it is
rotated, its generator is changed or the environment is removed, also when the
server is started again, the worktree is moved, or it changes branch. A secret
value that cannot be decrypted SHALL count as one that the environment does not
have, unless a resource uses it.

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

#### Scenario: The key was lost
- **WHEN** an environment has a secret text and a port, the server is started
  without the key, and `wtctl env` is run twice
- **THEN** both print the same new text
- **AND** the port is the same as before

### Requirement: Making missing values
`attach`, `env`, `exec` and `shell` SHALL make every value that the config in
force asks for, in any namespace, and that the environment does not have. They
SHALL make all of them or none. They SHALL NOT remove a value that the config
no longer asks for, and SHALL replace one only when its generator was changed.
Only `attach` SHALL replace one that a resource uses.

#### Scenario: A variable is added
- **WHEN** a worktree is attached, a variable with a generator is added to the
  config in force, and `wtctl exec` runs a program in that worktree
- **THEN** the program has a value for the new variable
- **AND** every value that was there is the same as before

#### Scenario: A variable is taken out and put back
- **WHEN** a variable with a generator is taken out of the config, `wtctl env`
  is run, the variable is put back, and `wtctl env` is run again
- **THEN** the first output does not hold the variable
- **AND** the second one holds the value it had in the beginning

#### Scenario: Two commands at once
- **WHEN** two `wtctl env` are run at the same moment in a worktree whose
  environment lacks a value
- **THEN** both print the same value

### Requirement: A generator that was changed
When the config gives a variable another generator than the one its value was
made with, the commands that make missing values SHALL replace the value, but
only `attach` when a resource uses it. Another kind and another option SHALL
both count. wtctl SHALL NOT change anything for a program that is running.

#### Scenario: The range is changed
- **WHEN** an environment has a port from the common range, the variable is given
  `range: web`, and `wtctl exec` runs a program
- **THEN** the program has a port from 20000 to 23999
- **AND** the old port is free for other environments

#### Scenario: Another part of the config is changed
- **WHEN** any other setting or variable is changed in the config
- **THEN** the port is the same as before

#### Scenario: A program is running
- **WHEN** a shell was started with `wtctl shell`, and the generator of `PORT` is
  changed
- **THEN** `PORT` in that shell is the same as before
- **AND** a shell that is started afterwards has the new value

#### Scenario: Another kind
- **WHEN** an environment has a port for `ID`, the variable is changed to
  `{ generate: text }`, and `wtctl env` is run
- **THEN** the value of `ID` is a text of 32 characters
- **AND** the port is free for other environments

#### Scenario: Another length
- **WHEN** an environment has a text of 32 characters, `length: 64` is added to
  the variable, and `wtctl env` is run
- **THEN** the value is another text, of 64 characters

### Requirement: The rotate command
`wtctl rotate` SHALL throw away every generated value that the current
worktree's environment has for the root namespace, those of its resources
included, and SHALL make a new one for each that the config in force or a
resource asks for there. It SHALL do so in any folder of the worktree, and
SHALL NOT ask for confirmation. It SHALL replace all of them or none.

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

#### Scenario: The password of a resource
- **WHEN** the root namespace has a resource with a password that wtctl made, and
  `wtctl rotate` is run
- **THEN** the password is another one than before

### Requirement: Rotating a part
`wtctl rotate --namespace <name>` SHALL do this for the values of another
namespace, those of its resources included. `wtctl rotate <variable>` SHALL do
it for one value of the root namespace, and with `--namespace <name>` for one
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

### Requirement: The output of rotate
In JSON, `data` SHALL hold the string `environment`, and the lists `rotated`
and `removed` of objects with the strings `namespace` and `name`, and a list
`renewed` of such objects for the resources that have a new value. The human
form SHALL name the same, and SHALL say that running programs keep the old
values. It SHALL NOT hold a value.

#### Scenario: A value is replaced and another removed
- **WHEN** `wtctl rotate --namespace web --json` replaces `web.PORT` and removes
  `web.OLD_PORT`
- **THEN** `data.rotated` is `[{"namespace":"web","name":"PORT"}]`
- **AND** `data.removed` is `[{"namespace":"web","name":"OLD_PORT"}]`

#### Scenario: There is nothing to do
- **WHEN** `wtctl rotate --all --json` is run and neither the config nor the
  environment has a generated value
- **THEN** the command succeeds and both lists are empty

#### Scenario: A resource is renewed
- **WHEN** `wtctl rotate --json` replaces the password of the resource `dev` of `root`
- **THEN** `data.renewed` is `[{"namespace":"root","name":"dev"}]`
- **AND** `data.rotated` holds nothing for `dev`
