# Proposal

## Why

Every worktree of a project gets the same value from the vault. That is right for
most keys, because there are few of them and a team shares them. But sometimes one
worktree needs another one, such as when two agents test payments and must not
write to the same account. The only way so far is a config of its own for that
worktree.

This change belongs to phase 1.

## What Changes

- `wtctl vault set STRIPE_KEY --environment` stores a value for the environment of
  the current worktree only. It takes the place of the project's value there, and
  every other worktree is left alone.
- `wtctl vault remove STRIPE_KEY --environment` removes it, and the project's value
  is used again.
- `wtctl vault list` says which values come from the environment.
- Such a value belongs to the environment, and is removed with it, by `detach` and
  by `cleanup`.
- The config does not change: `${vault.STRIPE_KEY}` gives whichever value applies.

### Out of scope

- Choosing the environment of another worktree by its ID.
- Handing out one of several keys to each environment.
- Keeping such a value after `detach`.
- Another value for one namespace. The config can refer to another name there.

### Requirements delivered

- **VLT-5**: a value for one environment. This change adds the requirement to
  `docs/prd.md`.
- **CLI-1** and **CLI-2** for the new flag.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `vault`: gains values of an environment, and the flag for them.
- `variables`: which of two values a reference gives.
- `environments`: `attach` takes values of the environment into account.

## Impact

- **Code:** the vault commands gain a flag. `wtctl-registry` gains a table, and
  removes its rows with the environment. The requests about the vault can name an
  environment.
- **Dependencies:** none.
- **Public interface:** the flag `--environment`, and `source` in the JSON of
  `vault list`, join the contract.

## Depends on

- `add-vault-values`
