# Proposal

## Why

`wtctl detach` and `wtctl cleanup` remove an environment without a question. So far that loses
only ports and random texts. With databases it loses data, and one wrong ID is enough.

This change belongs to phase 1.

## What Changes

- **BREAKING** `wtctl detach` and `wtctl cleanup` list what they will remove, and ask on the
  terminal whether to go on.
- `--yes`, or `-y`, answers in advance.
- **BREAKING** Without a terminal and without `--yes`, they change nothing and fail with
  `no_terminal`. An agent runs `wtctl detach --yes`.
- The error code `not_confirmed`, for any answer but yes.

The rule is the same in every worktree, the main checkout included.

### Out of scope

- A question in `attach`. It says what it rebuilt or removed.
- A question in `rotate`. It comes with the first resource that cannot keep its data.
- A setting that turns the question off.

### Requirements delivered

- **ENV-11** and **ENV-8**, as corrected below.
- **ENV-12**, for these commands.

This change also corrects `docs/prd.md`:

- ENV-11: `detach` and `cleanup` ask unless `--yes` is given.
- ENV-8: the main checkout needs no flag of its own. That the server never releases or removes its
  environment on its own stays.
- AGT-2 and section 4: an agent runs `wtctl detach --yes`.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cli`: how a command asks, `--yes`, and what happens without a terminal.
- `environments`: `detach` and `cleanup` ask first.

## Impact

- **Code:** a module in `cli` that asks. `detach` and `cleanup` use it. The private protocol gains a
  request for the names of the values that the vault has only for one environment.
- **Public interface:** the flag, and the error code `not_confirmed`. Scripts that run `detach` or
  `cleanup` have to add `--yes`.

## Depends on

- `add-resource-records`
