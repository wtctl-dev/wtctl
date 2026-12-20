# Spec Delta

## ADDED Requirements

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
