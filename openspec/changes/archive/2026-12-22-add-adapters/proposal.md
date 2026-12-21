# Proposal

## Why

Every kind of resource needs the same things around it: an order, a way to go on
after a crash, a way to notice changed settings, and a way to clean up. If each
adapter did this itself, each would do it differently. This change builds it once,
before the first adapter.

This change belongs to phase 1.

## What Changes

- The crate `wtctl-adapters`, with the interface that every adapter implements. It has
  no adapter yet.
- The orchestrator creates resources in the order of their links, finishes what was cut
  short, rebuilds what has changed settings, and removes what the config no longer has.
- `wtctl detach` and `wtctl cleanup` remove the resources of an environment before they
  drop it. What cannot be removed is named in a warning, and the command succeeds.
- Both commands gain `warnings` in their JSON output.
- The error code `resource_failed`.

A fake adapter in the tests shows that this works. `wtctl attach` already runs it, with no
resources until `add-resource-config` reads them from the config.

### Out of scope

- `resources` in the config: `add-resource-config`.
- Replacing a password while the data stays: `add-resource-renewal`.
- Any real adapter: `add-postgres`.
- Rebuilding what lives inside a resource that is rebuilt, such as the databases of a
  server. It comes with containers, in phase 3, because no kind before can hold another.
- `wtctl reset`. Whoever wants to start afresh runs `detach` and then `attach`.
- Cloning, and the choice of a start state. They come in phase 2.
- Suspending resources, and unattended removal. They come in phase 4.

### Requirements delivered

- **RES-1**, **RES-2**, **RES-3** and **RES-5**, as corrected below.
- **SRV-6** and **SRV-8**, the part of the CLI.
- **VAR-7** and **ENV-9**, for the names of resources.
- **CLI-4**, for resources.

This change also corrects `docs/prd.md`, as `docs/design/resources.md` explains:

- RES-2 and RES-3: no operation that resets a resource or lists what an adapter owns.
- RES-8 moves to phase 2.
- ENV-13, CLI-5 and POOL-4: there is no `reset`.
- CLI-4 and SRV-13: a removal that failed is not tried again.
- DKR-4 and the roadmap: shared containers move to "Direction, not yet committed".
- Section 5: the states "Provisioning" and "Failed" become the state of a resource.

### Open questions settled

- *Must two commands in the same worktree be kept from changing its environment at the
  same time?* No. There is no lock, because creating and removing can be repeated, and
  one person or agent works in a worktree.
- *What moves an environment out of "Provisioning" when the command that was setting it
  up was killed?* An environment has no such state. A resource stays unfinished, and
  the next `wtctl attach` finishes it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resources`: gains how resources are created, rebuilt and removed.

## Impact

- **Code:** the new crate `wtctl-adapters`, which `docs/constitution/rust.md` already
  plans, and a module `resources` in the orchestrator. `attach`, `detach` and `cleanup` use
  it.
- **Dependencies:** `sha2`, for the hash of the settings.
- **Public interface:** `warnings` in the output of `detach` and `cleanup`, and the
  error code `resource_failed`.

## Depends on

- `add-resource-records`
