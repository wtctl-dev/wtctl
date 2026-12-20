# variables Specification

## Purpose

The environment variables wtctl gives to an app: which namespace a command
works on, which variables that namespace has, and how they are handed over.
How variables are declared belongs to the project config.

## Requirements

### Requirement: The namespace of a folder
A command that works on a namespace SHALL take the one whose folder contains
the current folder. When there are several, it SHALL take the one whose folder
is the deepest.

#### Scenario: A folder inside an app
- **WHEN** `app` has the folder `.` and `web` has `apps/web`, and `wtctl env`
  is run in `apps/web/src`
- **THEN** it prints the variables of `web`

#### Scenario: Any other folder
- **WHEN** `app` has the folder `.` and `web` has `apps/web`, and `wtctl env`
  is run in `docs`
- **THEN** it prints the variables of `app`

#### Scenario: A folder whose name starts the same
- **WHEN** `app` has the folder `.` and `web` has `apps/web`, and `wtctl env`
  is run in `apps/web-admin`
- **THEN** it prints the variables of `app`

### Requirement: Naming a namespace
Such a command SHALL accept `--namespace <name>`, which takes the place of the
current folder.

#### Scenario: The flag is given
- **WHEN** `wtctl env --namespace web` is run at the root of the worktree
- **THEN** it prints the variables of `web`

### Requirement: No such namespace
When the current folder is in no namespace, and when `--namespace` names one
that the config does not have, the command SHALL fail with the error code
`namespace_not_found`. The message SHALL list the namespaces.

#### Scenario: Nothing is declared for the root
- **WHEN** the only namespace is `web` with the folder `apps/web`, and
  `wtctl env` is run at the root of the worktree
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names `web`

#### Scenario: A name that does not exist
- **WHEN** `wtctl env --namespace wbe` is run
- **THEN** the command fails with the error code `namespace_not_found`

### Requirement: The env command
`wtctl env` SHALL print the variables of one namespace, and no variable of
another. It SHALL change nothing, except that it makes generated values that are
missing or whose generator was changed.

#### Scenario: Two namespaces
- **WHEN** `app` declares `LOG_LEVEL: debug` and `web` declares
  `LOG_LEVEL: info`, and `wtctl env --namespace web` is run
- **THEN** the only value of `LOG_LEVEL` in the output is `info`

#### Scenario: A generated value
- **WHEN** `web` declares `PORT: { generate: port }` and
  `wtctl env --namespace web --json` is run
- **THEN** `data.variables` holds `PORT`, and its `value` is a string of digits

### Requirement: An attached worktree is needed
`env` SHALL work only in an attached worktree. When the worktree is not
attached, or the server does not know its environment, the command SHALL fail
with the error code `not_attached`, and the message SHALL name `wtctl attach`.
In a copy, it SHALL fail with `worktree_copied`. Without a server, it SHALL
fail with `server_not_running` when the worktree names an environment.

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl env` is run in a worktree that is not attached
- **THEN** the command fails with the error code `not_attached`
- **AND** the message names `wtctl attach`

#### Scenario: A copy
- **WHEN** `wtctl env` is run in a copy of an attached worktree
- **THEN** the command fails with the error code `worktree_copied`

### Requirement: The output of env
In JSON, `data` SHALL hold the strings `environment` and `namespace`, and
`variables`, a list of objects with the strings `name` and `value`, sorted by
name. In human form, each variable SHALL be printed as `NAME=value`, sorted by
name, with the value quoted for a POSIX shell when it needs to be. zsh SHALL
read the same value.

#### Scenario: JSON
- **WHEN** `web` declares `PORT: 3000` and `wtctl env --json` is run in its
  folder
- **THEN** `data.namespace` is `web`
- **AND** `data.variables` is `[{"name":"PORT","value":"3000"}]`

#### Scenario: A value with a space
- **WHEN** a namespace declares `GREETING: it's me` and `wtctl env` is run
- **THEN** a POSIX shell that evaluates the output has `GREETING` set to
  `it's me`

### Requirement: A config that is not included
When the current folder, or one between it and the folder of the namespace it
would belong to, holds a config that is not part of the project's config, the
command SHALL fail with the error code `namespace_not_found`. The message SHALL
name that file and `include`. When the root config uses `namespaces`, it SHALL
NOT advise to add the folder to `include`, because the two do not go together.
With `--namespace`, this SHALL NOT be checked.

#### Scenario: A new app was not added to the list
- **WHEN** the root config has the namespace `app` with the folder `.`,
  `apps/api/wtctl.yaml` is not included, and `wtctl env` is run in `apps/api`
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names `apps/api/wtctl.yaml` and `include`

#### Scenario: A second config in the other form
- **WHEN** the root config declares `web` under `namespaces` with the folder
  `apps/web`, `apps/web/wtctl.yaml` exists, and `wtctl env` is run in
  `apps/web`
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message says to put the settings into `namespaces`

#### Scenario: The namespace is named
- **WHEN** `wtctl env --namespace app` is run in the same folder
- **THEN** it prints the variables of `app`

### Requirement: An app that the base branch does not have
When a command fails because the current folder holds a config that is not
included, and the config in force comes from a branch, the message SHALL name
that branch and `wtctl attach --config`.

#### Scenario: An app added on a feature branch
- **WHEN** a branch adds `apps/api` with a config and includes it, the base
  branch does not have it, and `wtctl env` is run in `apps/api`
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names the base branch and `wtctl attach --config`

### Requirement: The exec command
`wtctl exec <program> [arguments]` SHALL run the program in the current folder,
with the variables of the namespace added to those wtctl was started with. A
variable of the namespace SHALL take the place of one of the same name.

#### Scenario: A variable is set
- **WHEN** the namespace declares `LOG_LEVEL: debug`, and
  `wtctl exec printenv LOG_LEVEL` is run in a shell where `LOG_LEVEL` is `info`
- **THEN** `debug` is printed

#### Scenario: The rest of the environment
- **WHEN** the shell has a variable `EDITOR` that the namespace does not
  declare, and a program is run through `wtctl exec`
- **THEN** the program has `EDITOR` with the value of the shell

#### Scenario: The folder
- **WHEN** `wtctl exec pwd` is run in a folder below the root of the worktree
- **THEN** that folder is printed

### Requirement: The arguments of the program
Everything that follows the name of the program SHALL be passed to it as it is,
also what looks like a flag of wtctl. Flags of wtctl come before the name. `--`
before the name SHALL be accepted.

#### Scenario: A flag that wtctl has too
- **WHEN** `wtctl exec printf %s --json` is run
- **THEN** `--json` is printed

#### Scenario: A namespace is named
- **WHEN** `wtctl exec --namespace web -- printenv LOG_LEVEL` is run
- **THEN** the value of `web` is printed

#### Scenario: No program
- **WHEN** `wtctl exec` is run without a program
- **THEN** the command fails with the error code `usage`

### Requirement: The program takes the place of wtctl
The program SHALL have the standard input, the standard output, the standard
error and the terminal that wtctl was started with. A signal that is sent to
wtctl after the program has started SHALL reach the program.

#### Scenario: Input is passed on
- **WHEN** `echo hello | wtctl exec cat` is run
- **THEN** `hello` is printed

#### Scenario: The program is stopped
- **WHEN** a program runs through `wtctl exec` and the process that was started
  as wtctl gets a signal to end
- **THEN** the program gets that signal
- **AND** no process of wtctl is left

### Requirement: The shell command
`wtctl shell` SHALL run the shell that the variable `SHELL` names, as `exec`
runs a program, and `/bin/sh` when `SHELL` is not set or is empty.

#### Scenario: The user's shell
- **WHEN** `SHELL` is `/bin/bash`, the namespace declares `LOG_LEVEL: debug`,
  and `echo 'echo $LOG_LEVEL' | wtctl shell` is run
- **THEN** `debug` is printed

### Requirement: When exec and shell run nothing
`exec` and `shell` SHALL choose the namespace and need an attached worktree as
`env` does, and SHALL fail with the same error codes. They SHALL NOT start the
program then.

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl exec touch made` is run in a worktree that is not attached
- **THEN** the command fails with the error code `not_attached`
- **AND** there is no file `made`

### Requirement: A program that cannot be started
When the program is not found or cannot be run, `exec` and `shell` SHALL fail
with the error code `exec_failed`, and the message SHALL name the program. It
SHALL be looked for on the `PATH` that the program would have.

#### Scenario: There is no such program
- **WHEN** `wtctl exec no-such-program` is run in an attached worktree
- **THEN** the command fails with the error code `exec_failed`
- **AND** the message names `no-such-program`

### Requirement: The value of a reference
A reference SHALL be replaced by the value that it refers to, in the environment
of the current worktree. References in that value SHALL be replaced first. What
was put in SHALL NOT be searched for references again.

#### Scenario: The address of another app
- **WHEN** `api` has the port 21374 in the environment of a worktree, `web`
  declares `API_URL: http://localhost:${api.PORT}`, and
  `wtctl exec --namespace web printenv API_URL` is run there
- **THEN** `http://localhost:21374` is printed

#### Scenario: A reference to a reference
- **WHEN** `HOST` is `localhost:${PORT}`, `BASE_URL` is `http://${HOST}`, and
  `PORT` is `21374`
- **THEN** the value of `BASE_URL` is `http://localhost:21374`

#### Scenario: The ID of the environment
- **WHEN** a variable holds `shop-${environment.id}` and the environment is
  `k7m2x9qd`
- **THEN** its value is `shop-k7m2x9qd`

#### Scenario: A value that looks like a reference
- **WHEN** `A` holds `$${B}` and `C` holds `${A}`
- **THEN** the value of `C` is `${B}`

### Requirement: No limit to the depth
wtctl SHALL accept references of any depth.

#### Scenario: A long chain
- **WHEN** a config holds 10,000 variables, each of which refers to the next, and
  `wtctl env` is run
- **THEN** the command succeeds

### Requirement: A value that is too long
When a variable with references becomes longer than a system can hand to a
program, which is 131,070 bytes for its name and its value together, a command
that gives the variables to somebody SHALL fail with the error code
`variable_too_long`. The message SHALL name the variable. The limit SHALL be the
same on every system.

#### Scenario: Values that double
- **WHEN** each of 40 variables holds a reference to the next one twice, and
  `wtctl exec` is run
- **THEN** the command fails with the error code `variable_too_long`
- **AND** no program was started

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
