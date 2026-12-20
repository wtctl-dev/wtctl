# Proposal

## Why

`wtctl env` prints the variables of an app, but nothing gives them to the app
yet. A person or an agent needs one way to run any program, so that it gets the
variables of its worktree and nothing has to be set by hand.

This change belongs to phase 1.

## What Changes

- `wtctl exec <program> [arguments]` runs a program in the current folder with
  the variables of the namespace. The program takes the place of wtctl: it has
  the terminal, gets the signals, and its exit status is what the caller sees.
- `wtctl shell` opens the user's shell with the variables.
- Both take `--namespace`, and need an attached worktree, as `env` does.
- One error code: `exec_failed`, for a program that cannot be started.

### Out of scope

- Starting or supervising an app. wtctl is gone once the program runs.
- Running one program in several namespaces.
- Files with variables, for tools that cannot be run through wtctl (VAR-3).

### Requirements delivered

- **VAR-2**: `exec` and `shell`. With `add-namespaces`, this completes it.
- **CLI-1** and **CLI-2** for the new commands, as far as they have output of
  their own.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `variables`: gains the two commands. `add-namespaces` introduces the
  capability.
- `cli`: the output and the exit status of a command that runs a program are
  those of the program.

## Impact

- **Code:** `src/cli/` gains two commands. `wtctl-exec` gains replacing this
  process by a program, with the part that differs between systems in
  `wtctl-platform`.
- **Dependencies:** none.
- **Public interface:** two commands and one error code join the contract.

## Depends on

- `add-namespaces`
