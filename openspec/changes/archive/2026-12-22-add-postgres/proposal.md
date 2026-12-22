# Proposal

## Why

Two agents that run the same tests in two worktrees write to the same database. This is the
problem that wtctl was started for. Everything around a resource is in place now, so this change
adds the first kind: a Postgres database on a server that already runs.

This change belongs to phase 1.

## What Changes

- The kind `postgres`. `dev: { kind: postgres }` gives each environment a database of its own, with
  a role that owns it.
- The server is the one that `psql` reaches in the developer's shell. The setting `server` names
  another one, with `host`, `port`, `user` and `password`.
- The outputs `URL`, `HOST`, `PORT`, `NAME`, `USER` and `PASSWORD`.
- `wtctl rotate` gives the role a new password, and the data is kept.
- `wtctl detach` and `wtctl cleanup` remove the database and the role. A database that the
  application created stays, and then the role stays too, with a warning.

wtctl calls `psql`, which has to be installed.

### Out of scope

- Starting a Postgres server. This comes with containers, in phase 3.
- Starting from a copy of another database. This comes in phase 2.
- Migrating and seeding. The developer runs it with `wtctl exec` until there are hooks.
- A role with fewer rights, or a choice of its rights.
- Settings for the database itself, such as its encoding.
- Finding a `psql` inside a container.

### Requirements delivered

- **PG-1** and **PG-3**.
- **PG-2**, as corrected below.
- **RES-4** and **RES-7**.
- **VLT-1**, the rest of it.

This change also corrects `docs/prd.md`, as `docs/design/resources.md` explains:

- PG-2: a role for each resource, not one for each environment.
- RES-7: the config chooses how environments are kept apart only where an adapter offers a choice.
- Known risks: the role of a database can change and delete everything on its server.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `postgres`: databases on a running Postgres server: where the server is, what each environment gets,
  what an app learns of it, and what is removed.

### Modified Capabilities

None.

## Impact

- **Code:** the module `postgres` in `wtctl-adapters`. `wtctl-exec` learns to give a program input.
- **Tests:** `tests/postgres.rs` with the feature `test-postgres`, which needs a server and `psql`.
- **Public interface:** the kind, its settings and its outputs.
- **Documents:** `README.md` shows an example and names the risk.

## Depends on

- `add-resource-renewal`
- `add-confirmation`
