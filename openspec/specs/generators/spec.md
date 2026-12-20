# generators Specification

## Purpose

The values that wtctl makes up for an environment, such as a port: when they
are made, how long they are kept, and what each kind of generator gives. How a
variable asks for one belongs to the project config.

## Requirements

### Requirement: A generated value
Each environment SHALL have a value of its own for every variable that the
config gives a generator. Once made, the value SHALL stay the same for as long
as the environment exists and the generator is the same, also when the server is
started again, the worktree is moved, or it changes branch.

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

### Requirement: Making missing values
`attach`, `env`, `exec` and `shell` SHALL make every value that the config in
force asks for, in any namespace, and that the environment does not have. They
SHALL make all of them or none. They SHALL NOT remove a value that the config no
longer asks for, and SHALL replace one only when its generator was changed.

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
made with, the commands that make missing values SHALL replace the value. Another
kind and another option SHALL both count. wtctl SHALL NOT change anything for a
program that is running.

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
