# Proposal

## Why

The CLI never starts a server on its own: a command that finds none fails.
After `add-server-start`, a developer therefore has to run
`wtctl server start` after every login, and a server that crashes stays down
until someone notices. Linux and macOS can both start a program at login and
start it again when it fails, so wtctl should hand that job to them.

This change belongs to phase 1.

## What Changes

- `wtctl server auto-start on` registers the server with the user's service
  manager, so that it starts at login: a systemd user service on Linux, and
  a launchd agent on macOS. When the command returns, a server is running
  under that service manager.
- `wtctl server auto-start off` removes the registration. A server that was
  running is still running afterwards.
- `wtctl server auto-start`, with no argument, reports whether auto-start is
  on. `wtctl server status` reports the same.
- While auto-start is on, the service manager starts the server again if it
  exits with a failure, and leaves it stopped after `wtctl server stop`.
  `wtctl server start` and `restart` start the server through the service
  manager, so it stays supervised.
- A server that lost its socket exits with a failure instead of status 0, so
  that the service manager starts it again.
- Three error codes: `auto_start_unavailable`, for a service manager that is
  missing or cannot be reached, `auto_start_failed`, for a service manager
  that refuses or a registration that does not fit, and
  `server_socket_lost`, for a server that lost its socket.

### Out of scope

- Starting the server at boot, before the user logs in. A systemd user
  service runs while the user has a session.
- Linux systems that use another service manager than systemd. There the
  server is started by hand with `wtctl server start`.
- Turning auto-start on from the install script. That belongs to the change
  that settles how releases are built and installed.
- Native Windows. The design names what it would need.

### Requirements delivered

- **SRV-14**: registering the server to start at login, as a launchd agent
  on macOS or a systemd user service on Linux, and removing the
  registration.
- **CLI-1** and **CLI-2** for the new command.

### Open questions settled

None. This change settles no open question from `docs/prd.md`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `server`: gains the `auto-start` command, what holds for a server under a
  service manager, and one more field in the output of `status`.
  `add-server-socket` introduces the capability, and `add-server-start` adds
  the commands this change extends.

## Impact

- **Code:** `src/cli/` gains the command, and `start` and `restart` learn to
  go through the service manager. `wtctl-platform` gains the description of
  a registration on each system: the file, its content and the commands.
  `wtctl-exec` gains the function that runs a program and waits for it.
- **Dependencies:** the `process` feature of `tokio`. No new crate.
- **The user's system:** `on` writes one file outside wtctl's own
  directories, a unit file under `~/.config/systemd/user/` or a property
  list under `~/Library/LaunchAgents/`, and `off` removes it.
- **Public interface:** one command, three error codes, and the `auto_start`
  field join the contract.

## Depends on

- `add-server-start`
