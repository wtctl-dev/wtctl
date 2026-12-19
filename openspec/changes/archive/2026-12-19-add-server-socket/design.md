# Design

## Context

`src/main.rs` starts the Tokio runtime and always runs the CLI. `src/server/`
and `src/protocol/` are empty modules, and `wtctl-model` is the only crate.
`cli::run` is not async, because the one command so far, `version`, talks to
nothing.

The conventions in `docs/constitution/rust.md` fix what this design builds
on:

- `cli` and `server` never use each other. What they share is in `protocol`
  and `orchestrator`.
- Code that differs between operating systems lives in `wtctl-platform`.
- There is no `unsafe` code, and nothing blocks the runtime.
- Integration tests drive the compiled binary.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A server that keeps nothing between requests, so it can be stopped at any
  moment and a request can always be sent again.
- Adding a request later means writing its message and its handler, and
  nothing about sockets, versions or who may connect.
- A test never touches the server of the person who runs it.

**Non-Goals:**

- Any request that reads or writes a record. There is no database yet.
- Starting a server from the CLI, detached or at login.
- Speed. The first requests are rare and small.

## Decisions

### 1. One request, one reply, and the connection closes

The CLI connects, sends one request, reads one reply, and the connection
closes. The server remembers nothing about the caller. A command that needs
several things from the server makes several connections.

Every request carries all it needs. From later changes on that includes the
ID of the environment it is about, so no request depends on an earlier one.

*Alternative:* a session, in which a connection stays open for a whole
command and the server ties state to it, such as a lock that is freed when
the connection drops. It is rejected because the server would then hold
state that a restart loses, and because nothing needs it: every resource is
recorded before it is created, so a command that dies leaves records that
the next run or a removal can work from.

### 2. A message is one line of JSON

A request and a reply are each one JSON object on one line, ended by a
newline. `serde_json` never writes a raw newline inside a compact document,
so the newline is a safe end mark. The server reads at most 1 MiB and waits
at most 5 seconds for the line, then closes the connection.

```
request   {"version":"0.1.0","request":"status"}
reply     {"version":"0.1.0","ok":{}}
refusal   {"version":"0.1.0","error":{"kind":"version_mismatch"}}
```

A reply always carries the server's own version. An error carries a kind and
no text: the CLI writes the message, because the CLI owns all wording.

The protocol stays private and may change in any release, with one
exception. These parts stay the same in every release, because a CLI must be
able to deal with a server of another version:

- a request holds `version` and `request`;
- a reply holds `version`, and either `ok` or `error` with a `kind`;
- the request `stop`, and the error kind `version_mismatch`.

*Alternative:* a length before each message, or a binary format. Both are
rejected for now: the messages are tiny, and a line of JSON can be read in a
log and written by hand in a test.

### 3. The version is checked before the request is understood

The server handles a request in this order:

```
read the line  -->  read `version` and `request` only
                      |
                      +-- request is `stop`      -->  stop, whatever the version
                      +-- version differs        -->  refuse: version_mismatch
                      +-- otherwise              -->  decode the request and handle it
```

The check comes before decoding, because a newer CLI may send a request this
server has never heard of. The right answer to that is "wrong version", not
"unknown request".

Versions are compared as text. Any difference is refused, in either
direction, so nothing needs to know which version is newer.

Only `stop` is let through by the server. `status` needs no exception there:
the refusal carries the server's version, and that is all `status` reports
about a server of another version. The CLI's `status` command reads a
`version_mismatch` refusal as "running, at this version".

*Alternative:* let the newer side win, with an older server replacing itself
from the new binary. It is rejected because the maintainer chose the plain
rule: a mismatch is an error, the message says to restart the server, and
the install script stops the server during an upgrade.

### 4. One rule for the directories, on Linux and macOS

`wtctl-platform` works out two directories from the XDG variables, as the
spec says. `HOME` is the fallback for the state directory. With neither
`XDG_STATE_HOME` nor `HOME`, there is no answer, and the command fails.

The same rule on macOS keeps the socket path short and gives tests their
isolation for free: a test points the variables at a temporary directory,
and wtctl needs no variable or flag of its own for that.

*Alternatives:* `~/Library/Application Support/wtctl` on macOS, or
`~/.wtctl` on both. Each needs a wtctl-specific override for tests and for
working on wtctl itself, and the first makes a long socket path on a system
that limits one to 104 bytes.

### 5. Two lock files decide which server runs, and which owns the socket

Before it listens, the server takes an exclusive lock on two files, with
`File::try_lock` from the standard library. If either is held, another server
is running, and this one fails with `server_already_running`. The operating
system frees a lock when the process ends, however it ends.

1. `server.lock` in the state directory, because the state directory is what
   a server owns. Two shells of one user can disagree about
   `XDG_RUNTIME_DIR`, and so about where the socket is. They agree about the
   state directory, so a second server is kept out wherever its socket would
   have been.
2. `server.sock.lock` beside the socket. Two servers can also have different
   state directories and one runtime directory, for example when only
   `XDG_STATE_HOME` is changed to work on wtctl itself. This lock keeps the
   second from taking the socket of the first.

With both locks held, any socket file still there was left by a dead server.
It is removed, and the server binds a new one.

The lock files are never deleted, so two servers can never each lock a
different file of the same name.

*Alternative:* decide by trying to connect to the socket. It is rejected
because two servers starting together could both find nothing to connect to.

### 6. Guards on the socket

1. The server creates its directories with mode `0700`. If one exists and
   belongs to the user, the server sets that mode. If it belongs to someone
   else, the server fails.
2. It sets the socket to mode `0600` after binding. The directory already
   keeps others out, so there is no moment when the socket is open to them.
3. For each connection it compares the caller's effective user ID, which
   Tokio's `peer_cred` returns, with its own, which `rustix` returns. Any
   other user is dropped without a reply, root included.

The first two are the real protection. The third costs one comparison and
holds even if a directory is opened up by mistake.

The CLI makes the same comparison with the server it has connected to, and
fails with `server_unreachable` when that is another user. The server refuses
a runtime directory it does not own, but the CLI creates nothing, so in a
shared directory such as `/tmp` it could otherwise talk to anyone's process.

### 7. Stopping

Three things stop the server: the `stop` request, the interrupt signal and
the terminate signal. All three take the same path:

1. Let the requests in flight finish, for at most 5 seconds altogether. New
   callers are still answered meanwhile, so a second `stop` waits for the
   same exit, and `status` still reports a server.
2. Remove the socket file.
3. Exit with status 0, which frees the locks.

*Alternative:* stop accepting connections first. It is rejected because the
socket still takes a caller's connection, so a `stop` or `status` that comes
in this time would wait, get no answer, and fail with `server_unreachable`.

For a `stop` request, the server replies first and then keeps that
connection open until the process ends. The CLI reads the reply and then
waits for the end of the stream, for at most 10 seconds. The end of the
stream therefore means the server is gone and its socket with it, and
`wtctl server stop` needs no polling.

### 8. `main` chooses between the CLI and the server

`cli` parses the command line, so it is `cli` that learns the user asked for
the server. It may not call `server`. So `cli::run` returns one of two
things: an exit status, or "run the server" with the chosen output format.
`main` matches on it, runs `server::run`, and hands the result back to the
CLI's output code as an error code and a message. Both of those types come
from `wtctl-model` and the standard library, so neither module names the
other.

`cli::run` becomes async, because sending a request waits on the socket.

### 9. The server's log

The server writes short lines on standard error: that it is listening and
where, why it is stopping, and each caller it refused. A small log module in
`src/server/` does all of it, so there is still one place per kind of
output.

Standard error is the only target. `add-server-start` points it at a file
when it starts a detached server, and a service manager can do the same.
The server needs no code for log files.

`docs/constitution/rust.md` says printing happens only in the CLI's output
code. It gains a sentence: the server writes its log through its own log
code, on standard error.

### 10. Telling "not running" from "cannot be reached"

| What the CLI sees | Meaning | A command that needs the server | `status` | `stop` |
| --- | --- | --- | --- | --- |
| No socket file or no directory for it, a path too long for a socket, or the connection is refused | No server | `server_not_running` | `running: false` | `stopped: false` |
| Connected, and a reply arrives | A server | carries on | `running: true` | stops it |
| Connected, but no readable reply within 5 seconds | Unknown | `server_unreachable` | `server_unreachable` | `server_unreachable` |
| The socket belongs to another user, or cannot be opened for another reason, such as permissions | Unknown | `server_unreachable` | `server_unreachable` | `server_unreachable` |

A refused connection is how a socket left by a dead server shows up, so it
counts as "no server".

The message of `server_not_running` names the socket it looked for, and says
to run `wtctl server`. `add-server-start` changes that to
`wtctl server start`. The message of `version_mismatch` says to stop the
server and run it again, and `add-server-start` changes that to
`wtctl server restart`. The specs fix only that each message says what to
do, so neither change to the wording touches them.

### 11. What `wtctl-platform` holds

The crate is created here, with four jobs:

- the two directories;
- the two locks;
- the local endpoint: listen so that only the owner can connect, accept only
  the owner, and connect;
- the interrupt and terminate signals.

`src/server/` and `src/cli/` see a listener and a stream, and never a path
permission or a user ID.

The Unix-only facilities, and what native Windows would use instead:

| Facility | Used for | On Windows |
| --- | --- | --- |
| Unix domain socket | The endpoint | A named pipe |
| File modes `0700` and `0600` | Keeping other users out | An access control list naming the user |
| Peer credentials and numeric user IDs | Checking the caller | The pipe client's security identifier |
| XDG variables and `HOME` | The directories | `%LOCALAPPDATA%` |
| Interrupt and terminate signals | Stopping | Console control events |

The lock needs nothing special: `File::try_lock` also works on Windows.

### 12. Dependencies

| Crate | What it is for | Why wtctl does not do it itself |
| --- | --- | --- |
| `rustix` | The server's own effective user ID, and sending a signal in tests | The standard library cannot ask for it, and calling the C library directly needs `unsafe`, which is forbidden. `rustix` offers the call as safe Rust. |
| `tokio` features `net`, `io-util`, `signal` and `time` | The socket, reading and writing lines, the two signals, and time limits | They are parts of the runtime wtctl already uses. |
| `tempfile` (tests only) | A private directory for each test, removed afterwards | Unique names and removal on every exit path are easy to get wrong. |

### 13. Tests

Each integration test points `XDG_STATE_HOME`, `XDG_RUNTIME_DIR` and `HOME`
at its own temporary directory, so tests run in parallel and never meet the
server of the person running them.

A test that needs a server starts `wtctl server` as a child process. The
standard library's `Command` is banned outside `wtctl-exec`, so the one test
helper that starts the server carries a lint exception with its reason.

The tests cover these:

- `status` and `stop` with no server, in human form and in JSON.
- A server is run: `status` reports it, a second `wtctl server` fails with
  `server_already_running`, and `stop` ends it with status 0 and no socket.
- The modes of the directory and the socket.
- A server killed outright leaves its socket. `status` then reports no
  server, and a new server starts.
- The terminate signal ends the server cleanly.
- A second `wtctl server` with another `XDG_RUNTIME_DIR` and the same state
  directory fails with `server_already_running`.
- So does one with another `XDG_STATE_HOME` and the same runtime directory.
- A hand-written request with another version is refused, and a hand-written
  `stop` with another version stops the server. These two tests also pin
  the part of the protocol that must never change.
- A `stop` is noticed when another request ended while it was on its way.
- A server that is stopping still answers `stop` and `status`.
- With a path too long for a socket, the server fails, and `status` and `stop`
  report that none is running.
- A listener in the test that answers with a `version_mismatch` refusal:
  `status` reports a running server of that version. One that closes without
  answering: `status` fails with `server_unreachable`.

The directory rule is unit-tested in `wtctl-platform`, because its cases
depend on variables that an integration test already overrides.

"Another user connects" has no automated test, because the plain test run
has only one user. The comparison is a single line, and the directory mode,
which is tested, is the guard in front of it. The CLI's check of the server
has none for the same reason.

That servers sharing a runtime directory keep each other out is also
unit-tested in `wtctl-platform`, with the first server's socket removed, so
that only the lock can do it.

## Risks / Trade-offs

- [A socket path may be at most 104 bytes on macOS and 108 on Linux, and a
  long home directory or `XDG_STATE_HOME` can exceed it] → The server fails
  with `server_start_failed`, and the message gives the limit and says to
  point `XDG_RUNTIME_DIR` at a shorter path.
- [`XDG_RUNTIME_DIR` can differ between two shells of one user, for example
  under `su` or in a cron job, so the CLI looks for the socket in another
  place than the server made it] → `status` and the `server_not_running`
  message both name the socket they looked for. A server run from that
  shell fails with `server_already_running`, because one lock is in the
  state directory, so there are never two.
- [Versions are compared as text, so two different builds with the same
  version number pass the check] → Work on wtctl itself uses its own
  directories through the XDG variables.
- [`~/.local/state` is not where macOS applications usually keep their
  files] → One rule for both systems and a short socket path are worth more
  here, and the variables let a user move it.
- [A file lock on a network filesystem may not behave, and the state
  directory is in the home directory by default] → `XDG_STATE_HOME` can
  point at a local disk. The database of `add-registry` lives in the same
  directory and needs a local disk for the same reason.

- [A caller that connects in the last moment, after the server has decided to
  exit, still gets no answer] → The gap is the few instructions between that
  decision and the removal of the socket. Running the command again gives the
  right answer.

## Open Questions

- The time limits of 5 and 10 seconds are first guesses. They can change
  without touching the specs once real use shows what is needed.
