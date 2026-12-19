# Proposal

## Why

After `add-server-socket`, the only way to have a server is to keep
`wtctl server` running in a terminal. A developer needs a server that
outlives the terminal, and one command to bring it up and one to replace it,
because a command that finds no server, or a server of another version,
fails and tells the user to run exactly those.

This change belongs to phase 1.

## What Changes

- `wtctl server start` starts a server that is detached from the terminal,
  and returns once that server answers. If a server of the same version is
  already running, it changes nothing and succeeds.
- `wtctl server restart` stops a running server of any version, then starts
  one. It is what a user runs after `version_mismatch`.
- A detached server writes its log to `server.log` in the state directory,
  and the log cannot grow without limit.
- A server whose socket has been removed exits, so that it cannot run on
  where no command can find it.
- The message of `server_not_running` now names `wtctl server start`, and
  the message of `version_mismatch` names `wtctl server restart`.

### Out of scope

- Starting a server at login, and restarting one that crashed. They are
  `add-server-auto-start`.
- Starting a server from another command. The CLI never does that: a command
  that needs the server and finds none fails.
- Any flag on `wtctl server` that detaches it. `start` is the one way to
  get a detached server, and what it starts is the plain `wtctl server`.
- Native Windows. The design names what it would need.

### Requirements delivered

- **SRV-1**, for `start` and `restart`. With `add-server-socket` this
  completes it.
- **SRV-10**, for `restart` working across versions.
- **CLI-1** and **CLI-2** for the two new commands.

### Open questions settled

None. This change settles no open question from `docs/prd.md`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `server`: gains the `start` and `restart` commands, what holds for a
  detached server and its log, and the exit of a server that lost its socket. `add-server-socket` introduces the
  capability.

## Impact

- **Code:** `src/cli/` gains the two commands. `src/server/` gains the
  timestamp on each log line, and the check that its socket is still there. `wtctl-platform` gains the setting that keeps
  a started program apart from the terminal, and the log file.
- **New crate:** `crates/wtctl-exec`, the one place a process is started. It
  begins with a single job: starting a program that outlives its parent.
- **Dependencies:** `tracing` and `tracing-subscriber`, for the server's log,
  and `close_fds`, so that a detached server does not keep its caller's files
  open.
- **Public interface:** two commands and their JSON join the contract.
  `wtctl server` itself does not change.

## Depends on

- `add-server-socket`
