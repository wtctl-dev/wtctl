# Proposal

## Why

wtctl has a CLI and no server. Ports, environment IDs and everything else
that must be unique across a user's projects need one process that hands
them out, and the unattended jobs need a process that keeps running. Before
the server can record anything, the CLI must be able to find it, talk to it,
and know that it is talking to the right version of it.

This change belongs to phase 1.

## What Changes

- `wtctl server` runs the server in the foreground until it is stopped.
- The server listens on a Unix socket in a directory that only its owner can
  use, checks the user ID of every caller, and opens no network port. One
  rule, the same on Linux and macOS, says where the directory is.
- At most one server runs for a user. A second one fails and leaves the
  first untouched.
- `wtctl server status` reports whether a server is running, its version and
  its socket.
- `wtctl server stop` asks the server to exit, and returns once it has.
- The CLI talks to the server one request at a time: one request, one reply,
  and nothing kept between them.
- Every request carries the version of the CLI that sent it. A server of
  another version refuses the request. `stop` and `status` are the two
  commands that work across versions.
- A command that needs the server and finds none fails and says how to start
  one. The CLI never starts a server on its own.
- Five error codes: `server_not_running`, `server_already_running`,
  `server_start_failed`, `server_unreachable` and `version_mismatch`.
- The foreground server writes its log on standard error, which the `cli`
  spec so far allows no successful command to do.

### Out of scope

- `wtctl server start` and `restart`, and the detached server with its log
  file. They are `add-server-start`.
- Starting the server at login. It is `add-server-auto-start`.
- The database. It is `add-registry`. The server in this change records
  nothing.
- Any request other than `status` and `stop`. Until a later change adds one,
  no command can fail with `version_mismatch` or `server_not_running`. Both
  are built and tested here, by tests that speak to the socket directly.
- The install script, which stops a running server during an upgrade. It
  belongs to the change that settles how releases are built.
- Native Windows. The design names what it would need.

### Requirements delivered

- **SRV-1**, for the foreground server, `status` and `stop`. `start` and
  `restart` come with `add-server-start`.
- **SRV-2**: a command that needs the server fails when none is running, and
  the CLI never starts one.
- **SRV-3**: one server per user, on a socket only its owner can use, with a
  user ID check on each connection and no network port.
- **SRV-7**, for the shape of the conversation: one request, one reply, and
  nothing held between them.
- **SRV-10**, except for the install script.
- **CLI-1** and **CLI-2** for the three new commands, which are built on the
  command frame.

### Open questions settled

None. This change settles no open question from `docs/prd.md`.

It does answer the question the command frame's design left open: a command
with nothing to report prints an empty object as `data`. The foreground
server is the first such command.

## Capabilities

### New Capabilities

- `server`: The wtctl server as a process: how it is run, stopped and
  inspected, where it keeps its files, who may talk to it, and how the CLI
  and the server agree on a version. What the server records belongs to
  other capabilities.

### Modified Capabilities

- `cli`: "Human output by default" says a successful command prints nothing
  on standard error. The foreground server becomes the one exception,
  because it writes its log there.

## Impact

- **Code:** `src/server/` gains the listener, the request handling and the
  log code. `src/protocol/` gains the messages and their framing. `src/cli/`
  gains the `server` commands and the code that sends a request. `main`
  chooses between the CLI and the server.
- **New crate:** `crates/wtctl-platform`. It holds the rule for the
  directories, the socket that only its owner can use, and the lock that
  keeps a second server out.
- **Dependencies:** `rustix`, more features of `tokio`, and `tempfile` for
  tests only. The design justifies each.
- **Conventions:** `docs/constitution/rust.md` says printing happens only in
  the CLI's output code. It gains one sentence for the server's log.
- **Public interface:** three commands, five error codes, and the JSON of
  `status` and `stop` join the contract that is declared stable at 1.0.

## Depends on

None.
