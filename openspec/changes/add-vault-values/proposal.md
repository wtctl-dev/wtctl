# Proposal

## Why

Some values only a developer has, such as the key of a payment service. They
cannot be in the config, which is committed, and wtctl cannot make them up. Today
they have to come from the shell of whoever runs a command, and an agent often
runs without that shell's profile. A developer needs to store such a value once,
and to have it in every worktree.

This change belongs to phase 1.

## What Changes

- `wtctl vault set STRIPE_KEY` stores a value for the project. It asks for the
  value on the terminal without showing it, or reads it from standard input.
- `wtctl vault set` without a name asks for each value that the config refers to
  and the vault does not have.
- `wtctl vault list` names the values, those that are missing included, and never
  prints one. `wtctl vault remove STRIPE_KEY` removes one.
- `STRIPE_KEY: ${vault.STRIPE_KEY}` in the config refers to a value of the vault,
  as `${shell.NAME}` refers to the shell.
- When the vault does not have the value, `env`, `exec` and `shell` warn, name the
  command that stores it, and do not set the variable. `attach` warns about every
  such value of the config, and succeeds all the same.
- Two error codes: `vault_value_invalid` and `no_terminal`.

### Out of scope

- Another value for one worktree. `add-vault-overrides` adds that.
- Handing out one of several keys to each environment. Such keys are few, and
  people share them across a team, which the server of one machine cannot see.
- A command that prints a single value. `wtctl env` prints the variables.
- Reading an env file into the vault.
- A list of the values of every project, and removing those of a project that is
  gone.
- Values from external secret managers.

### Requirements delivered

- **VLT-2**: a developer stores a value once per project.
- **VLT-3** and **VLT-4** for these values.
- **VAR-1** and **VAR-8**, in part: values of the vault as variables.
- **VAR-10** for references to the vault.
- **CFG-6**: the config names a secret and does not hold it.
- **ENV-12** for asking for a value.
- **CLI-1** and **CLI-2** for the new commands.

This change also edits VLT-2 and VAR-10 in `docs/prd.md`, which now name the
reference and the warning.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `vault`: gains the values of a project, and the commands for them.
- `project-config`: the new form of a reference.
- `variables`: where the value comes from, and what happens without one.
- `environments`: `attach` warns about values that are missing.

## Impact

- **Code:** `src/cli/` gains the command `vault`. `src/protocol/`, `src/server/`
  and `wtctl-registry` gain the requests and a table. `wtctl-config` reads the new
  form, and `src/orchestrator/` puts the values in. `wtctl-platform` reads from a
  terminal without showing what is typed.
- **Dependencies:** none. `rustix` is already used, and gains the feature
  `termios`.
- **Existing configs:** nothing changes for them. No namespace can be called
  `vault` since `add-references`.
- **Public interface:** three commands, two error codes, the form of the
  reference, and `warnings` in the JSON of `attach` join the contract.

## Depends on

- `add-secret-values`
