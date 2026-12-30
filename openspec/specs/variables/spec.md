# variables Specification

## Purpose

The environment variables wtctl gives to an app: which namespace a command
works on, which variables that namespace has, and how they are handed over.
How variables are declared belongs to the project config.

## Requirements

### Requirement: The root namespace
The root namespace SHALL be the one whose folder is `.`, whatever its name is. A command that works on a namespace SHALL take the root
namespace, except where the flag `--namespace` is needed. The current folder SHALL never make it take another one.

#### Scenario: In the folder of another namespace
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl env` is run in `apps/web/src`
- **THEN** it prints no variable, and fails with the error code `namespace_required`

#### Scenario: In a folder that belongs to no other namespace
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl env` is run in `apps/web-admin`
- **THEN** it prints the variables of `root`

#### Scenario: Another name
- **WHEN** the namespace with the folder `.` is called `shop`, and `wtctl env` is run
- **THEN** it prints the variables of `shop`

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
When a command fails because the config in force does not have the namespace that
`--namespace` names, or has no root namespace, and that config comes from a
branch, the message SHALL name that branch and `wtctl attach --config`.

#### Scenario: An app added on a feature branch
- **WHEN** a branch adds the namespace `api`, the base branch does not have it,
  and `wtctl env --namespace api` is run in a worktree of that branch
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names the base branch and `wtctl attach --config`

#### Scenario: A root namespace added on a feature branch
- **WHEN** a branch adds a namespace with the folder `.`, the base branch has
  none, and `wtctl env` is run in a worktree of that branch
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
the server or store it, unless a resource uses it or it is written into an env
file. `attach` SHALL store what a resource uses with the resource, and as a secret
value when the setting is a secret one. An env file SHALL hold the value of the
shell in which it was written.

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

#### Scenario: A resource uses it
- **WHEN** a setting of a resource holds `${shell.DB_HOST}`, the worktree is attached and
  then deleted, and `wtctl cleanup` is run in a shell without `DB_HOST`
- **THEN** the resource is removed from the host on which it was created

#### Scenario: A password from the shell
- **WHEN** a secret setting of a resource holds `${shell.DB_PASSWORD}`, the worktree is
  attached, and the file `wtctl.db` is searched for the password
- **THEN** it is not found

#### Scenario: An env file
- **WHEN** the root namespace has `env_files: [.env]` and a variable that holds `${shell.REGION}`, and
  `wtctl attach` is run in a shell in which `REGION` is `eu`
- **THEN** `.env` has `eu`, and the value is not in the database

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
When the config declares a variable that is not set because a value of the
shell or of the vault, or an output of a resource, is missing, `exec` and
`shell` SHALL start the program without a variable of that name, also when they
were started with one.

#### Scenario: The shell has another value
- **WHEN** `DATABASE_URL` holds `${shell.DEV_DB}`, the shell has no `DEV_DB` but
  a `DATABASE_URL` of its own, and a program is run through `wtctl exec`
- **THEN** the program has no `DATABASE_URL`

#### Scenario: The shell has a key that the vault does not have
- **WHEN** `STRIPE_KEY` holds `${vault.STRIPE_KEY}`, nothing is stored, the shell
  has a `STRIPE_KEY`, and a program is run through `wtctl exec`
- **THEN** the program has no `STRIPE_KEY`

### Requirement: The warning about a missing value
`env`, `exec` and `shell` SHALL warn about each variable of the namespace that
they do not set. The warning SHALL name the variable with its namespace, and the
variable that the shell does not have or the value that the vault does not have.
For a value of the vault, it SHALL name the command that stores it. They SHALL NOT
warn about a namespace that they do not use.

#### Scenario: A key is missing
- **WHEN** `STRIPE_KEY` of `web` holds `${shell.MY_STRIPE_KEY}`, the shell has no
  such variable, and `wtctl exec --namespace web npm test` is run
- **THEN** `npm test` is run
- **AND** a line on standard error names `web.STRIPE_KEY` and `MY_STRIPE_KEY`

#### Scenario: Another app
- **WHEN** only `api` refers to a variable that is missing, and
  `wtctl exec --namespace web npm test` is run
- **THEN** there is no warning

#### Scenario: A value of the vault is missing
- **WHEN** `STRIPE_KEY` of `web` holds `${vault.PAYMENT_KEY}`, nothing is stored,
  and `wtctl env --namespace web` is run
- **THEN** a line on standard error names `web.STRIPE_KEY` and
  `wtctl vault set PAYMENT_KEY`

### Requirement: Warnings in the JSON of env
In JSON, `data` of `wtctl env` SHALL also hold `warnings`, a list of objects with
the strings `name` and `message`. The name is that of the variable that is not set, or
`environment` when the environment is suspended. The list is empty when there is nothing
to warn about.

#### Scenario: A key is missing, in JSON
- **WHEN** `STRIPE_KEY` is not set because of the shell, and `wtctl env --json`
  is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`
- **AND** `data.variables` holds no `STRIPE_KEY`

### Requirement: The value of the vault
A reference to the vault SHALL give the value that is stored for the environment
of the current worktree when the command is run, or that of the project when the
environment has none.

#### Scenario: Two namespaces
- **WHEN** `api` and `web` each hold `${vault.STRIPE_KEY}`
- **THEN** `wtctl env --namespace api` and `wtctl env --namespace web` print the
  same value

#### Scenario: A value that looks like a reference
- **WHEN** the value of the vault is `a${PORT}` and `wtctl env` is run
- **THEN** the value of the variable is `a${PORT}`

#### Scenario: The environment has its own
- **WHEN** a value is stored for the project and another one for the environment,
  and `wtctl exec` runs a program in its worktree
- **THEN** the program has the value of the environment

#### Scenario: Many long values
- **WHEN** a namespace refers to several values of the greatest length, which are more
  than 1 MiB together, and `wtctl env` is run
- **THEN** it prints all of them

#### Scenario: The worktree is detached meanwhile
- **WHEN** an environment has a value of its own, and is removed while `wtctl exec`
  reads the values
- **THEN** the command fails with the error code `not_attached`, and starts no program

### Requirement: A vault value that is missing
When the vault has no value that a reference names, or cannot decrypt it, `env`,
`exec` and `shell` SHALL treat the variable that holds the reference, and any that
refers to it, as they do when a variable of the shell is missing.

#### Scenario: A key was never stored
- **WHEN** `STRIPE_KEY` holds `${vault.STRIPE_KEY}`, nothing is stored, and
  `wtctl exec npm test` is run
- **THEN** `npm test` is run without a `STRIPE_KEY`

#### Scenario: The key of the vault was lost
- **WHEN** a value is stored, the server is started without its key, and
  `wtctl env` is run
- **THEN** the command succeeds, and its output holds no variable that refers to
  the value

### Requirement: An environment's own vault value that is unreadable
When the environment has a value of its own that cannot be decrypted, a reference
to it SHALL count as missing, also when the project has a value. The warning SHALL
name the commands that store the value again and that go back to the value of the
project.

#### Scenario: The key was lost and the project's value is back
- **WHEN** the server was started without its key, `wtctl vault set STRIPE_KEY` was
  run, and `wtctl env` is run in a worktree that had a value of its own
- **THEN** its output holds no variable that refers to `STRIPE_KEY`
- **AND** a line on standard error names
  `wtctl vault set STRIPE_KEY --environment` and
  `wtctl vault remove STRIPE_KEY --environment`

### Requirement: The value of an output
A reference to an output of a resource SHALL give the output that the resource has in the
environment of the current worktree. `env`, `exec` and `shell` SHALL give it whether or not
the resource is ready, and SHALL NOT contact it.

#### Scenario: Two worktrees
- **WHEN** `DATABASE_NAME` holds `${resource.dev.NAME}`, and two worktrees are attached
- **THEN** `wtctl env` prints another value in each

#### Scenario: The resource was changed in the config
- **WHEN** a setting of a resource is changed in the config, and `wtctl exec` is run before
  the next `attach`
- **THEN** the program gets the outputs of the resource as it is

### Requirement: A resource that the environment does not have
When a variable refers to a resource that the environment does not have, or to an output of
one that cannot be told, `env`, `exec` and `shell` SHALL treat that variable, and any that
refers to it, as they do when a variable of the shell is missing. The warning SHALL name
`wtctl attach`. They SHALL NOT create the resource.

#### Scenario: A resource is added
- **WHEN** a worktree is attached, the resource `dev` and `DATABASE_URL:
  ${resource.dev.URL}` are added to the config in force, and `wtctl exec npm test` is run
- **THEN** `npm test` is run without a `DATABASE_URL`
- **AND** a line on standard error names `DATABASE_URL` and `wtctl attach`

#### Scenario: The key of the vault was lost
- **WHEN** a resource has a password, the server is started without its key, and
  `wtctl env` is run
- **THEN** its output holds no variable that refers to the password or to an address with it

### Requirement: Naming a variant
`env`, `exec` and `shell` SHALL accept `--variant <name>`, and SHALL then take that variant of the namespace that they
work on. Without the flag, they SHALL take the default values, also in a shell that `wtctl shell --variant` has opened.
In JSON, `data` of `env` SHALL hold `variant`, the name of the variant, or `null` without one.

#### Scenario: Running the tests
- **WHEN** `web` declares `LOG_LEVEL: debug` and its variant `test` declares `LOG_LEVEL: warn`, and
  `wtctl exec --namespace web --variant test printenv LOG_LEVEL` is run
- **THEN** `warn` is printed

#### Scenario: Without the flag
- **WHEN** the same is run without `--variant`
- **THEN** `debug` is printed

#### Scenario: The root namespace
- **WHEN** the root namespace has a variant `test`, and `wtctl env --variant test` is run in a folder that belongs to no other namespace
- **THEN** it prints the variables of that variant

### Requirement: No such variant
When the namespace does not have the variant that `--variant` names, the command SHALL fail with the error code
`variant_not_found`, and SHALL NOT fall back to the default values. The message SHALL list the variants of the
namespace. When the config in force comes from a branch, it SHALL also name that branch and `wtctl attach --config`.

#### Scenario: A misspelt name
- **WHEN** `web` has only the variant `test`, and `wtctl exec --namespace web --variant tset npm test` is run
- **THEN** the command fails with the error code `variant_not_found`, and the message names `test`
- **AND** `npm test` is not run

#### Scenario: Another app has it
- **WHEN** `web` has a variant `test` and the root namespace has none, and `wtctl env --variant test` is run
- **THEN** the command fails with the error code `variant_not_found`

### Requirement: The variables of a variant
A variant SHALL have every variable of its namespace and those that only it lists. For a variable that it lists, its own
value SHALL count, and for every other one that of the namespace.

#### Scenario: Only one differs
- **WHEN** `web` declares `LOG_LEVEL: debug` and `REGION: eu`, and `test` declares `LOG_LEVEL: warn`
- **THEN** `wtctl env --namespace web --variant test` prints `LOG_LEVEL=warn` and `REGION=eu`

#### Scenario: A variable that only the variant has
- **WHEN** `test` declares `CI: 1`, and `web` has no such variable
- **THEN** `wtctl env --namespace web --variant test` prints it, and `wtctl env --namespace web` does not

#### Scenario: Another database
- **WHEN** `api` has the resources `dev` and `test`, `DATABASE_URL: ${resource.dev.URL}`, and a variant `test` with
  `DATABASE_URL: ${resource.test.URL}`
- **THEN** `wtctl exec --namespace api --variant test npm test` runs the tests with the second database

### Requirement: References in a variant
In every variable of a variant, also in one that it does not list, `${NAME}` SHALL give the value of the variant. A
reference that names a namespace SHALL give the value that it names, whichever variant is used.

#### Scenario: A text that the variant does not list
- **WHEN** `web` declares `HOST: localhost` and `URL: http://${HOST}`, and `test` declares only `HOST: 127.0.0.1`
- **THEN** `URL` is `http://127.0.0.1` in `test`, and `http://localhost` without a variant

#### Scenario: The default value of the same variable
- **WHEN** `web` declares `NAME: shop`, and `test` declares `NAME: ${web.NAME}-test`
- **THEN** `NAME` is `shop-test` in `test`

#### Scenario: Another app is not switched
- **WHEN** `web` declares `API_URL: http://localhost:${api.PORT}`, both `api` and `web` have a variant `test`, and
  `wtctl env --namespace web --variant test` is run
- **THEN** `API_URL` has the default port of `api`

### Requirement: Warnings about a variant
A warning about a variable that is not set in a variant SHALL name the variable with its namespace and the variant.

#### Scenario: A key is missing in the variant
- **WHEN** `STRIPE_KEY` of `web.test` holds `${vault.STRIPE_TEST_KEY}`, nothing is stored, and
  `wtctl env --namespace web --variant test` is run
- **THEN** a line on standard error names `web.test.STRIPE_KEY` and `wtctl vault set STRIPE_TEST_KEY`

### Requirement: What exec says about the worktree
`exec` and `shell` SHALL also set `WTCTL_ENVIRONMENT`, the ID of the environment, `WTCTL_WORKTREE` and
`WTCTL_MAIN_CHECKOUT`, the absolute paths of the two roots, and `WTCTL_BRANCH`, the branch that is checked out. A variable that
has nothing to hold SHALL be removed, also when the caller has it. `env` SHALL NOT print them, and env files SHALL NOT hold them.

#### Scenario: A linked worktree
- **WHEN** the worktree `/home/me/shop-login` of the main checkout `/home/me/shop` is on the branch `login-page`, and `wtctl
  exec printenv WTCTL_MAIN_CHECKOUT WTCTL_WORKTREE WTCTL_BRANCH` is run in it
- **THEN** `/home/me/shop`, `/home/me/shop-login` and `login-page` are printed

#### Scenario: The main checkout
- **WHEN** a program is run with `wtctl exec` in the main checkout
- **THEN** `WTCTL_WORKTREE` and `WTCTL_MAIN_CHECKOUT` are the same

#### Scenario: No branch
- **WHEN** the worktree has no branch checked out, the caller has `WTCTL_BRANCH` set, and a program is run with `wtctl exec`
- **THEN** the program does not have `WTCTL_BRANCH`

#### Scenario: A bare repository
- **WHEN** a program is run with `wtctl exec` in a worktree of a bare repository
- **THEN** the program does not have `WTCTL_MAIN_CHECKOUT`

### Requirement: The flag in the folder of an app
When the config in force has a root namespace, and a command that works on a namespace is run without `--namespace` in the folder of
another namespace or below it, the command SHALL fail with the error code `namespace_required`. It SHALL run no program, and SHALL not
start a suspended environment. The message SHALL name the namespace of the folder and the root namespace, each with the flag that takes
it. When the folders of several namespaces hold the current one, the deepest SHALL count.

#### Scenario: A program in the folder of an app
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl exec npm run migrate` is run in `apps/web/src`
- **THEN** the command fails with the error code `namespace_required`, and `npm` is not run
- **AND** the message names `--namespace web` and `--namespace root`

#### Scenario: The root namespace is meant
- **WHEN** `wtctl env --namespace root` is run in `apps/web`
- **THEN** it prints the variables of `root`

#### Scenario: One app inside another
- **WHEN** `web` has `apps/web` and `api` has `apps/web/api`, and `wtctl env` is run in `apps/web/api`
- **THEN** the message names `--namespace api`, and not `--namespace web`

#### Scenario: A variant that only the root namespace has
- **WHEN** the root namespace has a variant `test`, and `wtctl exec --variant test npm test` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`

#### Scenario: A step of a hook
- **WHEN** a step of `web` in `apps/web` runs `wtctl exec --variant test npm run migrate`, and `wtctl attach` runs the step
- **THEN** that command fails with the error code `namespace_required`

#### Scenario: A suspended environment
- **WHEN** the environment is suspended, and `wtctl exec npm test` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`, and the environment is still suspended
