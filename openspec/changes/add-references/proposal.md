# Proposal

## Why

An app rarely needs a bare port. It needs a URL with the port in it, or the
address of another app in the same worktree. Both differ in every worktree, so
nobody can write them into the config as text.

This change belongs to phase 1.

## What Changes

- The text of a variable can refer to other values:

  | Reference | Gives |
  | --- | --- |
  | `${PORT}` | the variable `PORT` of the same namespace |
  | `${api.PORT}` | the variable `PORT` of the namespace `api` |
  | `${environment.id}` | the ID of the environment |

- A variable that is referred to can hold references itself. There is no limit
  to how deep this goes.
- Variables that refer to each other in a circle make the config invalid, and
  the message shows the whole circle. So does a reference to something that does
  not exist. Every command that needs the config checks both.
- `$${` gives the text `${`. Any other `$` stays as it is.
- **BREAKING**: text with `${` in it was taken as it is written, and now is a
  reference.
- **BREAKING**: ten words cannot be the name of a namespace, so that references
  can use them, now or later: `environment`, `env`, `shell`, `project`,
  `worktree`, `namespace`, `resource`, `vault`, `secret` and `wtctl`.
- One error code: `variable_too_long`.

### Out of scope

- Variables of the shell. `add-shell-references` adds them.
- Anything but putting in a value, such as a default as in `${PORT:-3000}`.
- References in other settings, such as `path` or the options of a generator.
- References to resources and to the vault. Neither exists yet.

### Requirements delivered

- **NS-3**: a namespace can refer to another's values.
- **VAR-10**, in part, which this change adds to the document: references within
  the config. Shell variables come with `add-shell-references`.
- **VAR-1**, in part: templates in the config.
- **VAR-7**, in part: with the ID of the environment, a config can build a name
  that is unique, such as the name of a Compose project.

This change also edits `docs/prd.md`, where it adds VAR-10.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: the form of references, what they can refer to, and the names
  that no namespace can have.
- `variables`: the value that a reference gives.

## Impact

- **Code:** `wtctl-config` reads references and checks them.
  `src/orchestrator/` puts the values in.
- **Dependencies:** none.
- **Existing configs:** a value that holds `${` changes its meaning or becomes
  invalid, and has to be written with `$${`. A namespace with one of the ten names
  needs another one, and its folder can stay as it is. Nothing is released yet.
- **Public interface:** the form of references, the ten names and one error code
  join the contract.

## Depends on

- `add-ports`
