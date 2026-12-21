# Spec Delta

## ADDED Requirements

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
for confirmation. When there is none, it SHALL succeed and say so.

#### Scenario: A value is removed
- **WHEN** a value is removed and `wtctl env` is run in a worktree that refers to it
- **THEN** the value is missing there
- **AND** the database holds nothing of it

#### Scenario: Twice
- **WHEN** `wtctl vault remove STRIPE_KEY` is run twice
- **THEN** both succeed, and the second says that there was no such value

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
