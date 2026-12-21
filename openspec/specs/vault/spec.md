# vault Specification

## Purpose

How the server keeps secret values: the key they are encrypted with, what is
never shown of them, and what happens when the key is lost. Which values are
secret belongs to the capability that has them.

## Requirements

### Requirement: Secret values are encrypted
The server SHALL store a secret value only in encrypted form. Neither the value
nor a part of it SHALL be readable in the database or in the server's log.

#### Scenario: Somebody gets the database
- **WHEN** an environment has a secret value and the file `wtctl.db` is searched
  for it
- **THEN** it is not found

#### Scenario: Two equal values
- **WHEN** two secret values are the same text
- **THEN** their encrypted forms in the database differ

### Requirement: A value that was changed in the database
The server SHALL notice when the encrypted form of a value was changed or
damaged, or was put in the place of another value, and SHALL treat the value as one
that it cannot decrypt.

#### Scenario: A byte is changed
- **WHEN** a byte of the encrypted form is changed in the database while the
  server is stopped, and `wtctl env` is run after its start
- **THEN** the command succeeds and prints a new value

#### Scenario: A value is copied over another one
- **WHEN** the encrypted form of a value of the project is copied into that of an
  environment, and `wtctl env` is run in its worktree
- **THEN** the value counts as one that cannot be decrypted

### Requirement: The key
The server SHALL keep the key in the file `vault.key` in the state directory.
Only the owner SHALL be able to read or write it. The server SHALL read it when
it starts, and SHALL create it with a random key when there is none. The key
SHALL be safely on disk before a value is encrypted with it.

#### Scenario: The first start
- **WHEN** a server starts and the state directory holds no `vault.key`
- **THEN** the file is there, and only its owner can read or write it

#### Scenario: The server is started again
- **WHEN** an environment has a secret value and the server is stopped and
  started
- **THEN** `wtctl env` prints the same value as before

#### Scenario: Others could read the file
- **WHEN** `vault.key` can be read by other users and a server starts
- **THEN** only its owner can read it

### Requirement: A lost key
When a secret value cannot be decrypted, it SHALL count as missing. The server
SHALL start all the same, and SHALL NOT delete the value. A value that is made or
set in its place SHALL overwrite it, encrypted with the present key.

#### Scenario: The key file was deleted
- **WHEN** the server is stopped, `vault.key` is deleted, and the server is
  started
- **THEN** it starts with a new key
- **AND** ports, texts that are not secret and environments are as before

#### Scenario: The key comes back
- **WHEN** a server was started without the key, no command has needed the secret
  value since, and the server is started again with the old `vault.key`
- **THEN** `wtctl env` prints the value from before the key was lost

### Requirement: A key file that cannot be used
When `vault.key` is there but cannot be read, or does not hold a key, the server
SHALL fail to start with the error code `server_start_failed`, and SHALL leave the
file as it is. The message SHALL name the file. When it does not hold a key, the
message SHALL say that a new key is made once the file is deleted.

#### Scenario: Half a key
- **WHEN** `vault.key` holds only a part of a key and `wtctl server` is run
- **THEN** the command fails with the error code `server_start_failed`
- **AND** the message names the file, which is unchanged

#### Scenario: The file cannot be read
- **WHEN** the system does not let the server read `vault.key`, and
  `wtctl server` is run
- **THEN** the command fails with the error code `server_start_failed`
- **AND** the file is unchanged

### Requirement: Values of a project
The vault SHALL hold values that a developer supplies, each under a name, for one
project. Every worktree, clone or copy whose config in force holds the ID of the
project SHALL use the same values. They SHALL be secret values, and SHALL stay
until they are overwritten or removed with a command.

#### Scenario: Another worktree
- **WHEN** `wtctl vault set STRIPE_KEY` was run in one worktree of a project, and
  another worktree is created and attached
- **THEN** `wtctl env` there prints the variable that refers to it

#### Scenario: Another project
- **WHEN** two projects refer to `STRIPE_KEY` and it was stored in one of them
- **THEN** it is missing in the other

#### Scenario: Every worktree is detached
- **WHEN** a value was stored, every worktree of the project is detached, and one
  is attached again
- **THEN** the value is there

### Requirement: Storing a value
`wtctl vault set <name>` SHALL store a value under that name, and SHALL overwrite
the one that is there without asking for confirmation. It SHALL NOT accept the
value on the command line. The value SHALL be used by every program that is
started afterwards.

#### Scenario: Before the first attach
- **WHEN** no worktree of a project is attached, and `wtctl vault set STRIPE_KEY`
  is run in one with a value
- **THEN** the command succeeds and the value is stored

#### Scenario: The team changes a key
- **WHEN** a value is stored under a name that has one, and `wtctl exec` runs a
  program in any worktree of the project
- **THEN** the program has the new value

#### Scenario: The value is an argument
- **WHEN** `wtctl vault set STRIPE_KEY sk_test_1` is run
- **THEN** the command fails with the error code `usage`
- **AND** the output does not hold `sk_test_1`

#### Scenario: The config does not refer to it
- **WHEN** the config does not refer to `NEW_KEY` and a value is stored for it
- **THEN** the command succeeds

### Requirement: The name of a value
The name of a value SHALL follow the rules for the characters in the name of a
variable. A command that is given another name SHALL fail with the error code
`usage`.

#### Scenario: A name with a hyphen
- **WHEN** `wtctl vault set stripe-key` is run
- **THEN** the command fails with the error code `usage`

### Requirement: Where the value comes from
When standard input is a terminal, `set` SHALL ask for the value there, and SHALL
NOT show what is typed. The terminal SHALL be set as before when the command ends,
also when a signal ends it. Otherwise it SHALL read all of standard input, and SHALL
leave out one line break at its end.

#### Scenario: On a terminal
- **WHEN** `wtctl vault set STRIPE_KEY` is run on a terminal and a value is typed
- **THEN** the value is stored, and is not on the screen
- **AND** the terminal shows what is typed again after the command

#### Scenario: The command is interrupted
- **WHEN** Ctrl-C is pressed while the command asks for a value
- **THEN** nothing is stored
- **AND** the terminal shows what is typed again

#### Scenario: The command is ended from outside
- **WHEN** the command asks for a value and gets the terminate signal
- **THEN** it ends, and the terminal shows what is typed again

#### Scenario: From a script
- **WHEN** `echo sk_test_1 | wtctl vault set STRIPE_KEY` is run
- **THEN** the value is `sk_test_1`

#### Scenario: Several lines
- **WHEN** a private key of several lines is given on standard input
- **THEN** the value holds every line

### Requirement: A value the vault does not take
`set` SHALL fail with the error code `vault_value_invalid` when the value is
empty, is not valid UTF-8, holds a NUL character, or is longer than 65,536 bytes.
On a terminal, it SHALL also fail with that code when the value has several lines or
holds a control character, and the message SHALL say how to store such a value.
What was stored before SHALL stay. The message SHALL NOT hold the value.

#### Scenario: The script before it failed
- **WHEN** `false | wtctl vault set STRIPE_KEY` is run and a value is stored under
  that name
- **THEN** the command fails with the error code `vault_value_invalid`
- **AND** the value is the same as before

#### Scenario: A private key is pasted
- **WHEN** `wtctl vault set TLS_KEY` asks on a terminal and a text of several lines
  is pasted
- **THEN** the command fails with the error code `vault_value_invalid`
- **AND** the value is the same as before

### Requirement: Storing everything that is missing
`wtctl vault set` without a name SHALL ask on the terminal for each value that any
namespace of the config refers to and that is missing, one after the other, and
SHALL store each as it is given. It SHALL skip one for which nothing is typed.

#### Scenario: A new clone
- **WHEN** the config refers to `STRIPE_KEY` and `MAIL_TOKEN`, neither is stored,
  and `wtctl vault set` is run on a terminal
- **THEN** it asks for both and stores what is typed

#### Scenario: It is interrupted
- **WHEN** a value was typed for the first name, and Ctrl-C is pressed at the
  second one
- **THEN** the first value is stored

#### Scenario: Nothing is missing
- **WHEN** the vault has every value that the config refers to, and
  `wtctl vault set` is run
- **THEN** the command succeeds and says so, also without a terminal

### Requirement: No terminal to ask on
When a value is missing and standard input is not a terminal, `wtctl vault set`
without a name SHALL store nothing and SHALL fail with the error code
`no_terminal`. The message SHALL list the names that are missing, and SHALL say
how to store one from standard input.

#### Scenario: An agent runs it
- **WHEN** `STRIPE_KEY` is missing and an agent runs `wtctl vault set`
- **THEN** the command fails with the error code `no_terminal`
- **AND** the message names `STRIPE_KEY` and `wtctl vault set STRIPE_KEY`

### Requirement: Listing the values
`wtctl vault list` SHALL name every value that is stored for the project or that
the config in force refers to, sorted by name. It SHALL say which are missing,
which cannot be decrypted, and which the config does not refer to. It SHALL NOT
print a value or a part of one.

#### Scenario: One of each
- **WHEN** `STRIPE_KEY` is stored, `MAIL_TOKEN` is not, the config refers to both,
  and `OLD_KEY` is stored and not referred to
- **THEN** `wtctl vault list` names all three, says that `MAIL_TOKEN` is missing
  and that the config does not use `OLD_KEY`

#### Scenario: The key was lost
- **WHEN** a value is stored, the server is started without its key, and
  `wtctl vault list` is run
- **THEN** it says that the value cannot be decrypted

### Requirement: Removing a value
`wtctl vault remove <name>` SHALL remove the value of the project, without asking
for confirmation. When there is none, it SHALL succeed and say so. When the answer of
the server was lost and the value is gone, it SHALL say that the value was removed.

#### Scenario: A value is removed
- **WHEN** a value is removed and `wtctl env` is run in a worktree that refers to it
- **THEN** the value is missing there
- **AND** the database holds nothing of it

#### Scenario: Twice
- **WHEN** `wtctl vault remove STRIPE_KEY` is run twice
- **THEN** both succeed, and the second says that there was no such value

#### Scenario: The server exits before it answers
- **WHEN** the server removes the value and exits before its answer arrives, and
  another server is running when the command asks again
- **THEN** the command succeeds and says that the value was removed

### Requirement: What the vault commands need
The commands of `wtctl vault` SHALL work in any folder of a worktree, whether or
not it is attached. They SHALL need the config in force, for the ID of the
project, and a server, and SHALL fail without one of them with the same error
codes as other commands.

#### Scenario: No server
- **WHEN** `wtctl vault list` is run and no server is running
- **THEN** the command fails with the error code `server_not_running`

#### Scenario: Outside a repository
- **WHEN** `wtctl vault list` is run in a folder that is in no git worktree
- **THEN** the command fails with the error code `not_in_worktree`

### Requirement: The output of the vault commands
In JSON, `data` SHALL hold the string `project`. For `set`, it SHALL also hold
`stored`, a list of names. For `remove`, it SHALL hold the string `name` and the
boolean `removed`. For `list`, it SHALL hold `values`, a list of objects with the
string `name`, the string `state`, which is `stored`, `missing` or `unreadable`,
and the boolean `used`, which says whether the config refers to it.

#### Scenario: A list in JSON
- **WHEN** the config refers to `STRIPE_KEY`, it is not stored, and
  `wtctl vault list --json` is run
- **THEN** `data.values` is
  `[{"name":"STRIPE_KEY","state":"missing","used":true}]`

#### Scenario: A value is stored
- **WHEN** `wtctl vault set STRIPE_KEY --json` stores a value
- **THEN** `data.stored` is `["STRIPE_KEY"]`
- **AND** the output does not hold the value

### Requirement: A value for one environment
`wtctl vault set <name> --environment` SHALL store the value for the environment
of the current worktree, whichever folder of the worktree it is run in. It SHALL
NOT change the value of the project, nor that of another environment.

#### Scenario: Two worktrees
- **WHEN** `STRIPE_KEY` is stored for the project, two worktrees are attached, and
  `wtctl vault set STRIPE_KEY --environment` stores another value in the first
- **THEN** `wtctl env` prints the new value in the first
- **AND** it prints the value of the project in the second

#### Scenario: The project has none
- **WHEN** nothing is stored for the project, and a value is stored with
  `--environment`
- **THEN** `wtctl env` prints it in that worktree
- **AND** the value is missing in every other one

### Requirement: A value of an environment is for one project
A value of an environment SHALL apply only while the config in force holds the ID of
the project that it was stored for. `set` and `remove` with `--environment` SHALL work
on the value for the project of the config in force.

#### Scenario: A config of another project
- **WHEN** an environment has its own `STRIPE_KEY`, and `wtctl attach --config` makes
  its worktree use a config of another project that refers to `STRIPE_KEY`
- **THEN** `wtctl env` does not print the value
- **AND** it prints it again after `wtctl attach --default-config`

### Requirement: The end of a value for one environment
A value of an environment SHALL be removed when the environment is. It SHALL stay
when the worktree is moved or changes branch, and when the value of the project is
overwritten or removed.

#### Scenario: Detached and attached again
- **WHEN** a worktree with a value of its own is detached and attached again
- **THEN** `wtctl env` prints the value of the project
- **AND** the database holds nothing of the old value

#### Scenario: Cleanup
- **WHEN** an environment with a value of its own is removed with `wtctl cleanup`
- **THEN** the database holds nothing of that value

#### Scenario: The project gets another key
- **WHEN** an environment has a value of its own, and `wtctl vault set STRIPE_KEY`
  is run in its worktree
- **THEN** `wtctl env` there prints the same value as before

### Requirement: Going back to the value of the project
`wtctl vault remove <name> --environment` SHALL remove the value of the
environment only. Without the flag, `remove` SHALL remove that of the project
only.

#### Scenario: Back to the shared key
- **WHEN** an environment has a value of its own, and
  `wtctl vault remove STRIPE_KEY --environment` is run in its worktree
- **THEN** `wtctl env` there prints the value of the project

### Requirement: What the flag needs
With `--environment`, `set` and `remove` SHALL need an attached worktree. When it
is not attached, they SHALL fail with the error code `not_attached`, and in a copy
with `worktree_copied`. `set` with the flag and without a name SHALL fail with the
error code `usage`.

#### Scenario: Not attached
- **WHEN** `wtctl vault set STRIPE_KEY --environment` is run in a worktree that is
  not attached
- **THEN** the command fails with the error code `not_attached`
- **AND** nothing is stored, for the project either

#### Scenario: No name
- **WHEN** `wtctl vault set --environment` is run
- **THEN** the command fails with the error code `usage`

### Requirement: Where a value in the list comes from
`wtctl vault list` SHALL report the value that applies in the current worktree, and
SHALL say when it is one of the environment. In JSON, each object SHALL also hold
`source`, which is `project`, `environment`, or `null` when the value is missing.

#### Scenario: One value is overridden
- **WHEN** `MAIL_TOKEN` and `STRIPE_KEY` are stored for the project, the
  environment has its own `STRIPE_KEY`, and `wtctl vault list --json` is run there
- **THEN** `source` is `project` for the first and `environment` for the second

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl vault list` is run in a worktree that is not attached
- **THEN** the command succeeds and lists the values of the project

### Requirement: The scope in the output
In JSON, `data` of `vault set` and `vault remove` SHALL also hold `environment`,
the ID of the environment when `--environment` was given, and `null` otherwise. The
human form SHALL say whether the value is that of the project or of the
environment.

#### Scenario: A value of the environment
- **WHEN** `wtctl vault set STRIPE_KEY --environment --json` stores a value in a
  worktree with the environment `k7m2x9qd`
- **THEN** `data.environment` is `k7m2x9qd`
