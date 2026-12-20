# Proposal

## Why

A generated value stays for as long as its generator in the config is the same.
That is right until another program takes the port, or until a value that the config no longer asks
for is left behind. The only way out of both is to detach the worktree, which
throws everything else away too.

This change belongs to phase 1.

## What Changes

- `wtctl rotate` throws away every generated value of the environment, and makes
  new ones for what the config asks for.
- `wtctl rotate --namespace web` does so for one namespace, and
  `wtctl rotate PORT --namespace web` for one value. The others are left alone.
- The current folder never decides what is rotated. A name without a namespace is
  an error.
- A value that the config no longer asks for is removed and not replaced. So the
  command also clears up what is left behind.
- It asks for no confirmation, and names everything that it replaced or removed.
- `wtctl status` names the values that the config no longer asks for.
- One error code: `not_generated`.

### Out of scope

- Restarting programs. They keep the old values until they are started again, and
  the command says so.
- Passwords that an adapter makes for a resource. Changing one also means
  changing it in the resource, which is up to the adapter.
- Rotating on a schedule.
- Bringing resources in line with the config (ENV-10).

### Requirements delivered

- **GEN-4**: a command replaces generated values.
- **CLI-1** and **CLI-2** for the new command.
- **CLI-5**: `rotate` joins the commands that agents use.

This change also edits GEN-4 in `docs/prd.md`, which now names the namespace.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `generators`: gains the command, and a value stays only until it is rotated.
- `environments`: `status` names values that are left behind.

## Impact

- **Code:** `src/cli/` gains a command. `src/protocol/`, `src/server/` and
  `wtctl-registry` gain one request.
- **Dependencies:** none.
- **Public interface:** one command, one error code, and `leftovers` in the JSON
  of `status` join the contract.

## Depends on

- `add-ports`
