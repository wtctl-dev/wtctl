# Proposal

## Why

Some values are known only to the shell that a command is run in, such as the
home folder, or a key that a developer keeps in their shell profile. A config can
only hold text, generated values and references to both, so it has no way to use
them.

This change belongs to phase 1.

## What Changes

- `${shell.NAME}` refers to the variable `NAME` of the shell that runs the
  command, as in `DATA_DIR: ${shell.HOME}/shop-data`. The CLI reads it each time,
  and the server never sees it.
- When the shell does not have the variable, the command warns and goes on. The
  variable of the config is then not set, and neither is any that refers to it.
- `exec` and `shell` also take such a variable away from the program if the
  caller's shell has one of the same name. So a value that was meant to be
  replaced is never used by accident.
- wtctl gets warnings. They are printed on standard error, and `wtctl env --json`
  also holds them.

### Out of scope

- A default for a variable that is missing.
- Making a variable required, so that the command fails without it.
- Hiding values. `wtctl env` prints what it read from the shell. Secret values
  come with the vault.
- Storing a value of the shell.

### Requirements delivered

- **VAR-10**, the rest of it: references to variables of the shell.
- **CLI-1** for warnings.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: the new form of a reference.
- `variables`: where the value comes from, and what happens without one.
- `cli`: a command that succeeds can print warnings on standard error.

## Impact

- **Code:** `wtctl-config` reads the new form. `src/orchestrator/` gets the
  variables of the shell from the CLI. `wtctl-exec` learns to take a variable
  away when it replaces the process. The output code of the CLI gains warnings.
- **Dependencies:** none.
- **Existing configs:** nothing changes for them. `add-references` already keeps
  the name `shell`.
- **Public interface:** the form of the reference, and `warnings` in the JSON of
  `env` join the contract.

## Depends on

- `add-references`
