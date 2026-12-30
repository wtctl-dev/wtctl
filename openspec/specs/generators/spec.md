# generators Specification

## Purpose

The values that wtctl makes up for an environment, such as a port: when they
are made, how long they are kept, and what each kind of generator gives. How a
variable asks for one belongs to the project config.

## Requirements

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

### Requirement: Values go with the environment
When an environment is removed, its generated values SHALL be removed with it,
and its ports SHALL be free for other environments.

#### Scenario: Detach
- **WHEN** a worktree with a port is detached
- **THEN** the database holds no generated value of that environment

### Requirement: Unique ports
The generator `port` SHALL give a port number that no other environment of the
user has, whichever project it belongs to. It SHALL choose at random among the
numbers it can give.

#### Scenario: Two projects
- **WHEN** worktrees of two projects are attached and each asks for a port
- **THEN** their ports are different

### Requirement: The ranges
A port SHALL come from one of three ranges: `web` from 20000 to 23999,
`database` from 24000 to 25999, and the common range from 26000 to 29999.
Nothing that a project or a user can set SHALL change them.

#### Scenario: A web app
- **WHEN** a variable holds `{ generate: port, range: web }`
- **THEN** its value is from 20000 to 23999

#### Scenario: No range is named
- **WHEN** a variable holds `{ generate: port }`
- **THEN** its value is from 26000 to 29999

### Requirement: A range is a hint
When the range that a variable names has no free port, or when wtctl does not
know a range of that name, the port SHALL come from the common range. The
environment SHALL keep that port, also when the range has a free one later.

#### Scenario: A name that does not exist
- **WHEN** a variable holds `{ generate: port, range: wbe }` and `wtctl env` is
  run
- **THEN** the command succeeds, and the value is from 26000 to 29999

#### Scenario: The range is full
- **WHEN** every port of the range `web` is taken and a variable asks for one
- **THEN** its value is from 26000 to 29999

#### Scenario: The range has room again
- **WHEN** an environment got a port from the common range because `web` was full,
  a port of `web` becomes free, and `wtctl env` is run
- **THEN** the environment keeps its port

### Requirement: Ports that are in use
A port that any program is using when the value is made SHALL NOT be given,
whichever address of the machine the program uses. When another program takes
the port later, wtctl SHALL NOT replace it on its own.

#### Scenario: Another program listens
- **WHEN** a program listens on a port of a range, on `127.0.0.1`, on `::1` or
  on every address, and environments ask for ports of that range
- **THEN** none of them gets that port

#### Scenario: The app is running
- **WHEN** an app listens on the port of its environment and `wtctl env` is run
- **THEN** the port is the same as before

### Requirement: No free port
When there is no port to give, the command SHALL fail with the error code
`no_free_port`, and the environment SHALL have the values it had before. When
the command is `attach` in a worktree that is not attached, the worktree SHALL
stay so.

#### Scenario: Everything is taken
- **WHEN** every port of the common range is taken and `wtctl attach` is run in
  a worktree whose config asks for one
- **THEN** the command fails with the error code `no_free_port`
- **AND** the worktree is not attached

### Requirement: The rotate command
`wtctl rotate` SHALL throw away every generated value that the current
worktree's environment has for the root namespace, those of its resources
included, and SHALL make a new one for each that the config in force or a
resource asks for there. It SHALL NOT ask for confirmation. It SHALL replace
all of them or none.

#### Scenario: The root namespace
- **WHEN** an environment has a port for `root.PORT` and one for `web.PORT`, a
  program listens on each, and `wtctl rotate` is run at the root of the worktree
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
it for one variable of the root namespace, and with `--namespace <name>` for one
of that namespace. None of them SHALL touch another value.

#### Scenario: One port
- **WHEN** a program listens on the port of `web.PORT`, and
  `wtctl rotate PORT --namespace web` is run in any folder of the worktree
- **THEN** `web.PORT` has another port than before
- **AND** every other value is the same as before

#### Scenario: One port of the root namespace
- **WHEN** a program listens on the port of `root.PORT`, and `wtctl rotate PORT`
  is run at the root of the worktree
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

### Requirement: What rotate needs
`rotate` SHALL need an attached worktree, the config and a server, and SHALL fail
without one of them with the same error codes as `env`.

#### Scenario: Not attached
- **WHEN** `wtctl rotate` is run in a worktree that is not attached
- **THEN** the command fails with the error code `not_attached`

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

### Requirement: Random text
The generator `text` SHALL give a text of lower-case letters and digits, each of
which is as likely as any other, from a source of random bytes that is fit for
keys. It SHALL have the number of characters that `length` says, and 32 without
it.

#### Scenario: Without a length
- **WHEN** a variable holds `{ generate: text }`
- **THEN** its value is 32 characters long and holds only lower-case letters and
  digits

#### Scenario: With a length
- **WHEN** a variable holds `{ generate: text, length: 8 }`
- **THEN** its value is 8 characters long

#### Scenario: Two worktrees with a text
- **WHEN** two worktrees are attached and the config asks for a text
- **THEN** each has another text, and keeps it

### Requirement: A secret text
The generator `text` with `secret: true` SHALL make a text as it does without it,
and the server SHALL keep it as a secret value of the vault. `env`, `exec` and
`shell` SHALL give it to a program or a person as they do any other. It SHALL be
removed with its environment.

#### Scenario: A program gets it
- **WHEN** `SESSION_KEY` holds `{ generate: text, secret: true }` and
  `wtctl exec printenv SESSION_KEY` is run twice
- **THEN** both print the same text of 32 characters

#### Scenario: In another variable
- **WHEN** `COOKIE` holds `v1:${SESSION_KEY}` and `wtctl env` is run
- **THEN** the value of `COOKIE` is `v1:` and the value of `SESSION_KEY`

#### Scenario: The worktree is detached
- **WHEN** a worktree with a secret text is detached
- **THEN** the database holds nothing of that value

#### Scenario: Left behind
- **WHEN** a variable with a secret text is taken out of the config and
  `wtctl status` is run
- **THEN** its name is among the values that are left behind

### Requirement: Marking a text as secret
Adding `secret: true` to a text, or taking it away, SHALL count as another option,
so that the value is replaced. `secret: false` SHALL mean the same as no `secret`.

#### Scenario: A text becomes secret
- **WHEN** an environment has a text, `secret: true` is added to the variable, and
  `wtctl env` is run
- **THEN** the value is another text

#### Scenario: Nothing changes
- **WHEN** an environment has a text, `secret: false` is added to the variable,
  and `wtctl env` is run
- **THEN** the value is the same as before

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

### Requirement: Rotate in the folder of an app
When the config in force has a root namespace, and `wtctl rotate` is run without `--namespace` and `--all` in the folder of another
namespace or below it, the command SHALL fail with the error code `namespace_required`, as `env` does there. Every value SHALL stay as it
is.

#### Scenario: Without a flag
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl rotate` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`
- **AND** every value is the same as before

#### Scenario: One variable
- **WHEN** both namespaces have a generated `PORT`, and `wtctl rotate PORT` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`
- **AND** both ports are the same as before

#### Scenario: Every namespace
- **WHEN** `wtctl rotate --all` is run in `apps/web`
- **THEN** the values of both namespaces are replaced
