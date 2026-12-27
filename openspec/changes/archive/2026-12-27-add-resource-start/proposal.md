# Proposal

## Why

`wtctl attach` leaves a resource alone once it is ready. That is right for a database on a server that
somebody else runs. A container can stop, such as when the machine is restarted, and then `attach` has to
start it again. A container also needs files of the worktree, and no adapter is told where that is.

This change belongs to phase 3. It prepares `add-compose`, and is tested with the fake adapter.

## What Changes

- `wtctl attach` asks the adapter of every ready resource to make sure that it runs. The data stays. For
  `postgres`, there is nothing to do.
- When that fails, `attach` fails, and the resource stays ready. The next `attach` tries again.
- Adapters get the folder of the namespace in the worktree for everything but the removal, which has to
  work without a worktree.
- `wtctl rotate` replaces nothing and names `wtctl attach` when it would have to renew a resource whose
  namespace is no longer in the config, because nobody can tell its folder.

### Out of scope

- Starting resources in `exec`, `env` or `shell`, or by the server.
- Stopping resources without removing them. Suspending comes in phase 4.
- A resource that lives inside another one: `add-nested-resources`.
- An action of its own in the output. A resource that was started again is `kept`.

### Requirements delivered

- **RES-2**, as corrected below, and **DKR-5**, for the part that the CLI starts containers.

This change also corrects `docs/prd.md`: RES-2 names the operations, and gets this one.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resources`: what `attach` does with a resource that is ready, what an adapter gets of the worktree, and what
  `rotate` needs for it.

## Impact

- **Code:** the trait `Adapter` and `Adapters` in `wtctl-adapters`, and the orchestrator, which calls the new
  operation and passes the folder on.
- **Public interface:** none of its own, because no built-in kind uses it yet.
- **Dependencies:** none are new.

## Depends on

None
