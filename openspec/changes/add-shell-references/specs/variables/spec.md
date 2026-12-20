# Spec Delta

## ADDED Requirements

### Requirement: The value of a shell variable
A reference to a variable of the shell SHALL give the value it has when the
command is run. An empty value counts as one. wtctl SHALL NOT send the value to
the server, and SHALL NOT store it.

#### Scenario: The home folder
- **WHEN** a variable holds `${shell.HOME}/shop-data`, `HOME` is `/home/ada`, and
  `wtctl env` is run
- **THEN** the value is `/home/ada/shop-data`

#### Scenario: Another shell
- **WHEN** a variable holds `${shell.REGION}`, and `wtctl env` is run in two
  shells in which `REGION` differs
- **THEN** each prints the value of its own shell

#### Scenario: Only wtctl knows the shell
- **WHEN** a variable of the config refers to one of the shell and `wtctl exec`
  was run
- **THEN** the value is not in the database

### Requirement: A shell variable that is missing
When the shell does not have a variable that a reference names, or when its
value is not valid UTF-8, `env`, `exec` and `shell` SHALL NOT set the variable
that holds the reference, nor any that refers to it. They SHALL set the others,
and SHALL go on. They SHALL NOT put an empty text in its place.

#### Scenario: A part of a path
- **WHEN** `DATA_DIR` holds `${shell.DATA_ROOT}/cache`, the shell has no
  `DATA_ROOT`, and `wtctl env` is run
- **THEN** the command succeeds, and its output holds no `DATA_DIR`

#### Scenario: A variable that depends on it
- **WHEN** `LOG_DIR` also holds `${DATA_DIR}/logs`
- **THEN** the output holds no `LOG_DIR` either

### Requirement: Nothing in place of a missing value
When the config declares a variable that is not set for this reason, `exec` and
`shell` SHALL start the program without a variable of that name, also when they
were started with one.

#### Scenario: The shell has another value
- **WHEN** `DATABASE_URL` holds `${shell.DEV_DB}`, the shell has no `DEV_DB` but
  a `DATABASE_URL` of its own, and a program is run through `wtctl exec`
- **THEN** the program has no `DATABASE_URL`

### Requirement: The warning about a missing value
`env`, `exec` and `shell` SHALL warn about each variable of the namespace that
they do not set. The warning SHALL name the variable with its namespace, and the
variable that the shell does not have. They SHALL NOT warn about a namespace that
they do not use.

#### Scenario: A key is missing
- **WHEN** `STRIPE_KEY` of `web` holds `${shell.MY_STRIPE_KEY}`, the shell has no
  such variable, and `wtctl exec npm test` is run in the folder of `web`
- **THEN** `npm test` is run
- **AND** a line on standard error names `web.STRIPE_KEY` and `MY_STRIPE_KEY`

#### Scenario: Another app
- **WHEN** only `api` refers to a variable that is missing, and `wtctl exec` is
  run in `web`
- **THEN** there is no warning

### Requirement: Warnings in the JSON of env
In JSON, `data` of `wtctl env` SHALL also hold `warnings`, a list of objects with
the strings `name`, the variable that is not set, and `message`. It is empty when
there is nothing to warn about.

#### Scenario: A key is missing, in JSON
- **WHEN** `STRIPE_KEY` is not set because of the shell, and `wtctl env --json`
  is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`
- **AND** `data.variables` holds no `STRIPE_KEY`
