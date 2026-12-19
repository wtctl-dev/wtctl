# Proposal

## Why

The server of `add-server-socket` records nothing. Every later piece of
phase 1 needs it to remember something: environments and their IDs, ports,
resources and vault values. Those records must survive a crash, must never
be half-written, and must still be readable by the next release of wtctl.
That is one decision, and it is better made once, before the first record,
than inside the change that adds environments.

This change belongs to phase 1.

## What Changes

- The server keeps its records in one SQLite database, `wtctl.db` in the
  state directory, which only its owner can read. The server creates it the
  first time it starts.
- Only the server opens the database. The CLI reads and changes records by
  asking the server.
- The database records the version of its layout. A server brings an older
  layout up to date before it answers anything, and refuses to start on a
  layout newer than it knows, with the new error code `database_too_new`.
- Every change is applied entirely or not at all, and the server answers a
  request only once its change is safely on disk.
- `wtctl server status` reports the path of the database and the version of
  its layout.

### Out of scope

- Any record. The first layout is empty, and each later change adds the
  tables it needs. This change can therefore only be checked by creating,
  reopening and refusing a database, and by tests inside the crate.
- Vault values, and their encryption. They will live in this database, and
  the change that adds the vault says how. That change also settles the rule
  in `docs/constitution/rust.md` that keeps `wtctl-vault` from depending on
  `wtctl-registry`.
- Backing up, repairing or exporting the database.
- Going back to an older wtctl after a newer one has changed the layout.
  The older server refuses to start, and that is all.

### Requirements delivered

- **SRV-5**: only the server writes the registry.
- **SRV-9**: registry state survives a crash or a restart of the server.
- **SRV-7**, for atomic changes: a change is applied entirely or not at all.
- **SRV-4**, in part: there is one database for all of a user's projects.
  The first change that records a project completes it.

### Open questions settled

None. This change settles no open question from `docs/prd.md`.

It adds a fact to one that stays open, "How are release binaries built and
published?": SQLite is compiled into the binary, so a release build needs a
C compiler for each target.

## Capabilities

### New Capabilities

- `registry`: The server's durable record. It covers where the record is
  kept, who may open it, how its layout changes between releases, and what
  survives a crash. What is recorded belongs to the capability that records
  it.

### Modified Capabilities

- `server`: the output of `wtctl server status` gains the database's path
  and layout version. `add-server-socket` introduces the capability.

## Impact

- **Code:** `src/server/` opens the database when it starts and answers the
  status request with its path and layout version. `src/cli/` prints the two
  new fields.
- **New crate:** `crates/wtctl-registry`. It holds the database: opening it,
  its layout and how the layout changes, and the one way to make a change.
- **Dependencies:** `rusqlite`, with SQLite compiled in. The design
  justifies it.
- **Building wtctl:** a C compiler is needed from now on, on a developer's
  machine and in CI.
- **Public interface:** one error code and two fields of `status` join the
  contract.

## Depends on

- `add-server-socket`
