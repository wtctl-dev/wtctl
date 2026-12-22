# env-files Specification

## Purpose

The files, such as `.env`, that wtctl writes the variables of an app into, for tools that read files and
for programs that are started without `wtctl exec`: when they are written, in what form, and what is
reported.

## Requirements

### Requirement: What is written
`wtctl attach` SHALL write each file that the `env_files` of a namespace of the config in force names. The
file SHALL hold every variable of that namespace that has a value, with the value that `wtctl exec` gives a
program in the same shell, and no other variable. It SHALL hold no reference.

#### Scenario: The same as exec
- **WHEN** `web` in `apps/web` has `env_files: [.env.local]` and the variables `PORT: { generate: port }` and
  `API_URL: http://localhost:${api.PORT}`, and `wtctl attach` is run
- **THEN** `apps/web/.env.local` holds `PORT` and `API_URL`, each with the value that
  `wtctl exec --namespace web printenv` prints

#### Scenario: Two files
- **WHEN** a namespace has `env_files: [.env, .env.local]`, and `wtctl attach` is run
- **THEN** both files hold the same

#### Scenario: Two worktrees
- **WHEN** `root` has a generated port and `env_files: [.env]`, and two worktrees are attached
- **THEN** the `.env` of each has another port

#### Scenario: The main checkout
- **WHEN** `wtctl attach` is run in the main checkout
- **THEN** it writes the files there too

### Requirement: The whole file is replaced
wtctl SHALL replace the whole file, whatever it held and whoever wrote it, also when git tracks it. It SHALL
NOT ask first. The first line SHALL be a comment that says that wtctl writes the file.

#### Scenario: A file of the developer
- **WHEN** the worktree has a `.env` that holds `MY_KEY=1`, the root namespace has `env_files: [.env]` and no
  variable `MY_KEY`, and `wtctl attach` is run
- **THEN** `.env` holds the variables of the namespace, and no `MY_KEY`

#### Scenario: A file that was copied
- **WHEN** the main checkout is attached, `copy` and `env_files` of the root namespace both name `.env`, and
  `wtctl attach` is run in a new worktree
- **THEN** the `.env` of the worktree has the port of its own environment

### Requirement: No other file is touched
wtctl SHALL NOT write or remove an env file that the config in force does not name. A file that was written
SHALL stay when the config no longer names it, and after `wtctl detach` and `wtctl cleanup`.

#### Scenario: No env files
- **WHEN** no namespace has `env_files`, the worktree has a `.env`, and `wtctl attach` is run
- **THEN** the `.env` is as before

#### Scenario: Detach
- **WHEN** `.env` was written and `wtctl detach --yes` is run
- **THEN** the worktree still has the `.env`

### Requirement: The commands that write
`attach` SHALL write the files after every resource is ready and after it has copied. `rotate` SHALL write
those of every namespace after it has replaced the values. `env`, `exec` and `shell` SHALL NOT write any.

#### Scenario: A password is rotated
- **WHEN** `.env` holds the address of a database, and `wtctl rotate` replaces its password
- **THEN** an app that reads `.env` can connect to the database

#### Scenario: Another namespace is rotated
- **WHEN** the file of `web` holds the port of `api`, and `wtctl rotate --namespace api` gives `api` another port
- **THEN** the file of `web` has the new port

#### Scenario: The config is changed
- **WHEN** a variable is added to the config in force, and `wtctl exec` is run and then `wtctl attach`
- **THEN** the file does not have the variable after the first, and has it after the second

### Requirement: Storing a value of the vault
When `wtctl vault set` has stored a value and a namespace of the config in force has `env_files`, its human
form SHALL say that `wtctl attach` writes the value into them. It SHALL NOT write a file.

#### Scenario: A key is replaced
- **WHEN** the root namespace has `env_files: [.env]`, and a value is stored with `wtctl vault set STRIPE_KEY`
- **THEN** `.env` is as before
- **AND** the output names `wtctl attach`

### Requirement: The form of the file
Each variable SHALL be one entry `NAME=value`, sorted by name. The value SHALL be in quotes when it needs to
be, so that the usual readers of such files for Node, Python and Ruby, Docker Compose and a POSIX shell all
read the value that `exec` gives. A value that holds a `$` MAY be read differently by a reader that expands
variables also in single quotes.

#### Scenario: Values that need quotes
- **WHEN** variables hold `it's me`, `say "hi"`, `a #b`, `a\nb` with a backslash, a value of two lines, and a
  text with spaces at both ends, and the file is read by each of these readers
- **THEN** each reads every value as `wtctl exec` gives it

#### Scenario: A simple value
- **WHEN** a variable holds `postgresql://user:password@localhost:5432/name`
- **THEN** the value is in the file without quotes

### Requirement: A value that the file cannot hold
When these readers cannot all read a value in any one form, such as one with both kinds of quotes, the
variable SHALL be left out of the file. The command SHALL succeed, and SHALL warn with the name of the
variable and the file.

#### Scenario: Both kinds of quotes
- **WHEN** `GREETING` of `web` holds `it's "me"`, and `wtctl attach` is run
- **THEN** the file has the other variables and no `GREETING`
- **AND** a line on standard error names `web.GREETING` and the file

### Requirement: A variable without a value
A variable that `wtctl env` would not set SHALL be left out of the file. The command SHALL succeed, and SHALL
warn as `env` does. `attach` SHALL NOT warn twice about one value of the vault that is missing.

#### Scenario: The shell does not have it
- **WHEN** `REGION` holds `${shell.MY_REGION}`, the shell has no such variable, and `wtctl attach` is run
- **THEN** the file has no `REGION`
- **AND** a line on standard error names `root.REGION` and `MY_REGION`

#### Scenario: The vault does not have it
- **WHEN** `STRIPE_KEY` holds `${vault.STRIPE_KEY}`, nothing is stored, and `wtctl attach` is run
- **THEN** the file has no `STRIPE_KEY`
- **AND** exactly one line on standard error names `wtctl vault set STRIPE_KEY`

### Requirement: A file that is right already
wtctl SHALL leave a file alone whose content is what it would write, so that a program that watches the file
sees no change. When every file is right, the command SHALL NOT fail because `.wtctl` cannot be written to.

#### Scenario: Attach is run twice
- **WHEN** `wtctl attach` is run twice, and nothing has changed in between
- **THEN** the second run does not change the modification time of the file

#### Scenario: Nothing can be written
- **WHEN** every env file is right, nothing can be written to `.wtctl`, and `wtctl attach` is run
- **THEN** the command does not fail because of the env files

### Requirement: Who can read the file
Only the user SHALL be able to read and write the file, also when others could do so before.

#### Scenario: A file that others could read
- **WHEN** every user can read the `.env` of the worktree, and `wtctl attach` is run
- **THEN** only its owner can read it

### Requirement: A file that git does not ignore
When git tracks a file or does not ignore it, `attach` SHALL write it all the same, and SHALL warn with its
path that secrets in it can be committed.

#### Scenario: No line in .gitignore
- **WHEN** no `.gitignore` covers `.env`, the root namespace has `env_files: [.env]`, and `wtctl attach` is run
- **THEN** the file is written
- **AND** a line on standard error names `.env` and `.gitignore`

#### Scenario: A file that git tracks
- **WHEN** `.gitignore` holds `.env`, but `.env` was committed, and `wtctl attach` is run
- **THEN** the file is written, and there is a warning about it

### Requirement: Links and env files
When the file is a symbolic link, wtctl SHALL put a file in the place of the link, and SHALL NOT change the file
that the link leads to. When a folder on the way to it is a symbolic link, the command SHALL fail.

#### Scenario: A link to the main checkout
- **WHEN** the `.env` of a worktree is a link to that of the main checkout, and `wtctl attach` is run in the
  worktree
- **THEN** the worktree has a `.env` of its own
- **AND** that of the main checkout is as before

#### Scenario: A folder is a link
- **WHEN** `apps/web` is a link to a folder outside the worktree, and `web` has `env_files: [.env]`
- **THEN** `wtctl attach` fails, and nothing is written in the other folder

### Requirement: An app that the branch does not have
When the worktree does not have the folder of a namespace, or the folder is empty, wtctl SHALL write none of its
files, and SHALL NOT create the folder. Git leaves an empty folder for a submodule that was not fetched.

#### Scenario: An older branch
- **WHEN** the config in force has `web` in `apps/web` with `env_files: [.env]`, the branch of the worktree has no
  `apps/web`, and `wtctl attach` is run
- **THEN** the command succeeds, and the worktree has no `apps/web`

#### Scenario: A submodule that was not fetched
- **WHEN** `apps/web` is a submodule, `web` has `env_files: [.env]`, and `wtctl attach` is run in a new worktree
- **THEN** the command succeeds, and `apps/web` is still empty

### Requirement: A file that cannot be written
When a file cannot be written, the command SHALL fail with the error code `environment_file_failed`, and the
message SHALL name the path. The file SHALL be as before, or complete. After a failure in `rotate`, the message
SHALL also say that the values are replaced and that `wtctl attach` writes the files. After a failure in `attach`,
standard error SHALL also name each resource that was removed.

#### Scenario: There is a folder in its place
- **WHEN** the root namespace has `env_files: [.env]`, `.env` is a folder, and `wtctl attach` is run
- **THEN** the command fails with the error code `environment_file_failed`, and the message names `.env`
- **AND** the worktree is attached

#### Scenario: A resource was removed before
- **WHEN** a database was taken out of the config, an env file cannot be written, and `wtctl attach` is run
- **THEN** the command fails with the error code `environment_file_failed`
- **AND** a line on standard error says that the database was removed

### Requirement: Env files in the output
In JSON, `data` of `attach` and `rotate` SHALL also hold `env_files`, a list of objects with the strings `path`,
`namespace` and `action`, and with `variant`, a string or `null`. It SHALL be sorted by `path`, which starts at the
root of the worktree. `action` is `written` or `kept`. The human form SHALL name each one that was written. Neither
SHALL hold a value.

#### Scenario: One is new and one is there
- **WHEN** `apps/api/.env` is right already, `apps/web/.env.local` is missing, and `wtctl attach --json` is run
- **THEN** `data.env_files` holds the first with the action `kept`, and the second with `written`

### Requirement: Warnings in the output of rotate
In JSON, `data` of `rotate` SHALL also hold `warnings`, a list of objects with the strings `name` and `message`,
sorted by name. It is empty when there is nothing to warn about. `rotate` SHALL NOT warn about what git ignores.

#### Scenario: A value is missing
- **WHEN** `STRIPE_KEY` of `root` holds `${vault.STRIPE_KEY}`, nothing is stored, the namespace has `env_files`, and
  `wtctl rotate --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `root.STRIPE_KEY`

### Requirement: The files of a variant
`attach` and `rotate` SHALL also write each file that the `env_files` of a variant names. It SHALL hold every variable
that the variant has, as `wtctl exec --variant` gives them, also those that the variant does not list. All other
rules for env files SHALL hold for it. The files of the namespace SHALL hold no value of a variant.

#### Scenario: A file for tests
- **WHEN** `web` in `apps/web` has `env_files: [.env]`, `LOG_LEVEL: debug` and `REGION: eu`, its variant `test` has
  `env_files: [.env.test]` and `LOG_LEVEL: warn`, and `wtctl attach` is run
- **THEN** `apps/web/.env.test` holds `LOG_LEVEL=warn` and `REGION=eu`
- **AND** `apps/web/.env` holds `LOG_LEVEL=debug` and `REGION=eu`

#### Scenario: A variant without files
- **WHEN** `web` has `env_files: [.env]`, and its variant `test` has no `env_files`
- **THEN** `wtctl attach` writes no file for `test`
