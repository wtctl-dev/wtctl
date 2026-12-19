# Design

## Context

After `add-server-socket`, the server takes a lock, listens, and answers the
`status` and `stop` requests. It keeps nothing between requests and nothing
on disk. Each request is handled on its own, and several can be in flight at
once.

`docs/constitution/rust.md` reserves `wtctl-registry` for "durable state,
and the allocation of ports and IDs", and lets it depend on `wtctl-model`
and `wtctl-platform`. It also says nothing may block the async runtime.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A later change adds a table and the code that uses it, and nothing about
  files, transactions or versions.
- A change cannot be written in a way that leaves it half-applied.
- An upgrade of wtctl never needs a manual step for the database.

**Non-Goals:**

- Any table. The first layout is empty.
- Speed under load. A user has tens of environments, and a write happens
  when a person or an agent runs a command.
- More than one process using the database. The server is the only one.

## Decisions

### 1. SQLite, compiled into the binary

The records are small, related to each other, and must be unique in ways a
database can enforce, such as one port per environment and name. They must
survive a crash and change shape between releases. SQLite does all of that
in one file, and its command-line program can read the file when something
needs looking into.

wtctl uses it through `rusqlite` with its `bundled` feature, which compiles
SQLite into the binary. wtctl stays a single file with nothing to install.

*Alternatives:*

- *One file that the server rewrites whole.* It is the least code, but the
  server would hold every rule about uniqueness and every change of layout
  by hand.
- *A key and value store written in Rust.* It avoids the C compiler, but
  offers no constraints between records and no standard tool to read the
  file.
- *The system's own SQLite.* It breaks "nothing to install", and the version
  would differ from machine to machine.

### 2. One file, closed to other users

The database is `wtctl.db` in the state directory, which
`add-server-socket` already creates with mode `0700`. The server creates the
file itself, empty and with mode `0600`, before SQLite opens it, so the file
is never open to others even for a moment. SQLite gives its journal file the
same mode as the database.

### 3. The layout version is the database's own number

SQLite keeps a whole number for the application in the file's header,
`user_version`. wtctl uses it as the layout version, so a database with no
tables at all still says which layout it has.

The crate holds an ordered list of steps. Step *n* takes the layout from
version *n - 1* to version *n*. When the server opens the database:

```
 version in the file      what happens
 -----------------------  ----------------------------------------------
 0 (a new, empty file)    every step runs, in order
 lower than the list      the missing steps run, in order
 equal to the list        nothing
 higher than the list     fail: database_too_new, the file is not touched
```

Each step and the change of the number are one transaction, so a step that
fails leaves the database at the version before it.

The list starts with one step, which creates nothing. It is there so that a
new database is at version 1 and the code that runs steps exists and is
tested before the first table needs it.

Steps are only ever added. A released step is never edited, because some
user's database has already run it.

### 4. Safe on disk before the answer

The server sets four things on its connection:

- **The journal stays the default rollback journal.** SQLite's other mode
  is faster when several connections write, but it needs shared memory and
  does not work on every filesystem. wtctl has one connection and few
  writes, so it gains nothing from it.
- **`synchronous` is `EXTRA`.** With the rollback journal, a transaction
  ends when its journal file is deleted. `FULL` flushes the change, but not
  the deletion, so a loss of power just after it could bring the journal
  back and undo a change the server has answered for. `EXTRA` flushes the
  deletion too, which is what "the server answers only once the change is
  safely on disk" needs.
- **`fullfsync` is on.** On macOS, a plain flush may leave the data in the
  disk's own cache. The setting does nothing on other systems.
- **`foreign_keys` is on.** SQLite leaves it off unless asked, and later
  tables will rely on it.

### 5. One connection, and one change at a time

The crate opens one connection and keeps it for the life of the server.
SQLite's calls block, so every use of the connection runs on the runtime's
blocking threads, behind a lock that lets one in at a time. That lock is
held for the length of one change and never between requests. It is not a
lock on an environment, which SRV-7 rules out.

The crate offers one way to make a change: a function that takes the work,
runs it inside a transaction on a blocking thread, and commits. The work
cannot commit or forget to: returning an error undoes all of it.

Two requests that arrive together therefore run one after the other, each
as a whole. That is what makes "allocate a port" safe when two commands ask
at the same instant, with no lock anywhere else in the server.

### 6. The database is opened before the server answers

The server starts in this order: take the lock, create the socket, open the
database, bring its layout up to date, answer. The lock of
`add-server-socket` is in the state directory, beside the database, so the
server that holds it is the only one that can reach this file.

Opening the database can take seconds, when another program has it locked or
a step is slow. The socket is there by then, so a command that comes in that
time waits for its answer. Without the socket, `stop` would report that no
server was running, and `start` that the server had failed, just before one
came up.

A server that answers has a database it can use. A server that cannot use
its database answers nobody: it removes its socket and exits, and a command
that was waiting finds that no server is running.

When the server was started by `wtctl server start`, the reason for the
failure is in the log, and `start` reports `server_start_failed` and names
the log, as it already does.

### 7. Only the server uses the crate

wtctl is one binary, so Cargo cannot stop `src/cli/` from using
`wtctl-registry`. The rule is kept by convention and review: only
`src/server/` names the crate. The crate's own comment says so.

### 8. Status

The reply to a `status` request gains the path of the database and its
layout version, and the CLI prints them. A reply from a server of another
version is a refusal that carries only that server's version, so the two
fields are absent then, as the spec says.

### 9. Dependencies

| Crate | What it is for | Why wtctl does not do it itself |
| --- | --- | --- |
| `rusqlite`, with `bundled` | The database | Durable, atomic storage with constraints and layout changes is a database's whole job, and SQLite is the most widely used and tested one there is. |
| `tokio` feature `rt`, in the crate | Running blocking calls off the async threads | It is part of the runtime wtctl already uses. |

`rusqlite` contains `unsafe` code, as any binding to a C library must. The
rule against `unsafe` is about wtctl's own code, which gains none.

### 10. Platforms

Nothing in the crate is specific to an operating system, except the file
mode, which `wtctl-platform` sets as it does for the socket.

Building is where the platforms show. SQLite is C, so every machine that
builds wtctl needs a C compiler: a developer's Linux or macOS machine, CI,
and each target of a release build. Native Windows is not ruled out: SQLite
and `rusqlite` both support it.

### 11. Tests

- **In the crate**, against a database in a temporary directory:
  - a new database is created with mode `0600` and at the newest version,
    and opening it again changes nothing;
  - the code that runs steps, given a list made for the test: missing steps
    run in order, and a step that fails leaves the version and the content
    as they were;
  - a version higher than the list is refused, and the file's bytes are
    unchanged;
  - a change that fails after its first write leaves nothing, and a change
    that returned is there after the database is closed and opened again.
    These two use a table the test creates, since the layout has none.
- **Through the binary:** a started server leaves `wtctl.db` with mode
  `0600`, `status` reports its path and layout, `status` with no server
  creates no file, and a file that is not a database makes `wtctl server`
  fail with `server_start_failed`. `start` and `stop` wait for a server
  whose database is locked by another program, and then report it.

A test that kills the whole machine is not possible. That a committed change
survives a loss of power rests on SQLite and on the settings of decision 4,
and the test of closing and reopening checks the part wtctl wrote.

## Risks / Trade-offs

- [Release builds need a C compiler for every target] → This is noted for
  the open question on how releases are built. Compiling SQLite into Rust
  programs for Linux and macOS is common practice.
- [The first build compiles SQLite and takes longer] → It is compiled once
  and cached.
- [A developer can open `wtctl.db` with another program and change it while
  the server runs] → Reading it is safe and is the point. Writing to it is
  the same as editing any program's state by hand, and the documentation
  will say not to.
- [Someone deletes `wtctl.db` while the server runs] → The server keeps
  working on the removed file until it stops, and the next start creates an
  empty database. What wtctl had created is then unknown to it. This is the
  reason nothing but the server writes there, and why the state directory
  is not a place for caches.
- [An empty first layout tests little] → The code that runs steps and the
  one way to make a change are tested with a list and a table made for the
  test, so the first real table does not find them untested.

## Open Questions

None.
