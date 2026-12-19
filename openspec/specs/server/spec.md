# server Specification

## Purpose

The wtctl server as a process: how it is run, stopped and inspected, where it
keeps its files, who may talk to it, and how the CLI and the server agree on
a version. What the server records belongs to other capabilities.

## Requirements

### Requirement: The foreground server
`wtctl server` SHALL run the server in the foreground until it is stopped,
and SHALL then exit with status 0. It SHALL write its log on standard error.
With `--json`, it SHALL print its one JSON document when it exits, and `data`
SHALL be an empty object.

#### Scenario: The server is run
- **WHEN** `wtctl server` is run and no server is running
- **THEN** it keeps running
- **AND** `wtctl server status` reports a running server

#### Scenario: The server is stopped by a command
- **WHEN** `wtctl server stop` is run while `wtctl server` is running
- **THEN** `wtctl server` exits with status 0

#### Scenario: The server is stopped by a signal
- **WHEN** a running `wtctl server` receives the interrupt or the terminate
  signal
- **THEN** it exits with status 0
- **AND** its socket is gone

#### Scenario: The server exits with `--json`
- **WHEN** a server run as `wtctl server --json` is stopped
- **THEN** standard output is `{"schema_version":1,"data":{}}`

### Requirement: One server per user
At most one server SHALL run for a user. `wtctl server` SHALL fail with the
error code `server_already_running` when one is already running, and SHALL
leave that server untouched.

#### Scenario: A second server is run
- **WHEN** `wtctl server` is run while a server is running
- **THEN** the command fails with the error code `server_already_running`
- **AND** the first server still answers `wtctl server status`

#### Scenario: A second server is run with another runtime directory
- **WHEN** a server is running, and `wtctl server` is run with
  `XDG_RUNTIME_DIR` set to another directory and the same state directory
- **THEN** the command fails with the error code `server_already_running`

### Requirement: Where the server keeps its files
The state directory SHALL be `wtctl` inside `XDG_STATE_HOME`, or inside
`~/.local/state` when that variable is unset. The runtime directory SHALL be
`wtctl` inside `XDG_RUNTIME_DIR`, or the state directory when that variable
is unset. A variable that does not hold an absolute path SHALL count as
unset. The socket SHALL be `server.sock` in the runtime directory. The rule
SHALL be the same on Linux and macOS.

#### Scenario: The runtime variable is set
- **WHEN** a server is run with `XDG_RUNTIME_DIR` set to `/run/user/1000`
- **THEN** its socket is `/run/user/1000/wtctl/server.sock`

#### Scenario: The runtime variable is unset
- **WHEN** a server is run with `XDG_RUNTIME_DIR` and `XDG_STATE_HOME` unset
- **THEN** its socket is `~/.local/state/wtctl/server.sock`

#### Scenario: The state variable is set
- **WHEN** a server is run with `XDG_STATE_HOME` set to `/data/state` and
  `XDG_RUNTIME_DIR` unset
- **THEN** its socket is `/data/state/wtctl/server.sock`

### Requirement: Only the owner can use the socket
The server SHALL create its directories and its socket so that only their
owner can use them. It SHALL check the user ID of every caller, and SHALL
close the connection of any other user, root included, without answering. It
SHALL open no network port.

#### Scenario: The files are closed to other users
- **WHEN** a server is running
- **THEN** only the owner can enter the directory that holds the socket
- **AND** only the owner can read or write the socket

#### Scenario: Another user connects
- **WHEN** a process of another user connects to the socket
- **THEN** the server closes the connection without answering

### Requirement: A server that cannot start
`wtctl server` SHALL fail with the error code `server_start_failed` when it
cannot create its directories or its socket. The message SHALL say what
could not be created. Nothing SHALL be left running.

#### Scenario: The runtime directory cannot be created
- **WHEN** `wtctl server` is run and its runtime directory cannot be created
- **THEN** the command fails with the error code `server_start_failed`
- **AND** `wtctl server status` reports that no server is running

### Requirement: The status command
`wtctl server status` SHALL report whether a server is running, and SHALL
succeed in both cases. In JSON, `data` SHALL hold the boolean `running` and
the path of the socket as `socket`. When a server is running, `data` SHALL
also hold that server's version as `version`. The command SHALL never start
a server.

#### Scenario: A server is running
- **WHEN** `wtctl server status --json` is run while a server of version
  0.1.0 is running
- **THEN** `data.running` is `true` and `data.version` is `0.1.0`
- **AND** `data.socket` is the path of the socket

#### Scenario: No server is running
- **WHEN** `wtctl server status --json` is run and no server is running
- **THEN** `data.running` is `false`, and `data` holds no `version`
- **AND** wtctl exits with status 0
- **AND** no server has been started

#### Scenario: A server died and left its socket behind
- **WHEN** a server was killed without the chance to remove its socket, and
  `wtctl server status` is run
- **THEN** it reports that no server is running

### Requirement: The stop command
`wtctl server stop` SHALL ask the server to exit, and SHALL return once the
server has exited and its socket is gone. It SHALL succeed when no server is
running. In JSON, `data` SHALL hold the boolean `stopped`, which is `false`
when there was no server to stop.

#### Scenario: A server is running
- **WHEN** `wtctl server stop --json` is run while a server is running
- **THEN** `data.stopped` is `true`
- **AND** when the command returns, the server has exited and its socket is
  gone

#### Scenario: No server is running
- **WHEN** `wtctl server stop --json` is run and no server is running
- **THEN** `data.stopped` is `false`
- **AND** wtctl exits with status 0

### Requirement: The CLI and the server are the same version
Every request SHALL carry the version of the CLI that sent it. When that
version differs from the server's own, the server SHALL refuse the request,
and the command SHALL fail with the error code `version_mismatch`. The
message SHALL name both versions and say how to replace the server.

#### Scenario: A request comes from another version
- **WHEN** a command of version 0.2.0 that needs the server, other than
  `wtctl server stop` and `wtctl server status`, is run while a server of
  version 0.1.0 is running
- **THEN** the server refuses its request
- **AND** the command fails with the error code `version_mismatch`

### Requirement: Stopping and inspecting across versions
`wtctl server stop` SHALL stop a server of any version. `wtctl server
status` SHALL report a server of another version as running, with that
server's version. What the two commands need from the server SHALL stay the
same in every release.

#### Scenario: A server of another version is stopped
- **WHEN** `wtctl server stop` of version 0.2.0 is run while a server of
  version 0.1.0 is running
- **THEN** the server exits

#### Scenario: A server of another version is inspected
- **WHEN** `wtctl server status --json` of version 0.2.0 is run while a
  server of version 0.1.0 is running
- **THEN** `data.running` is `true` and `data.version` is `0.1.0`

### Requirement: A command that needs the server
A command that needs the server SHALL fail with the error code
`server_not_running` when no server is running, and the message SHALL say
how to start one. The CLI SHALL NOT start a server on its own. `wtctl server
status` and `wtctl server stop` are the exceptions, and each says above what
it does instead.

#### Scenario: No server is running
- **WHEN** a command that needs the server is run and no server is running
- **THEN** the command fails with the error code `server_not_running`
- **AND** no server has been started

### Requirement: A server that cannot be reached
When the socket accepts a connection but no answer that the CLI can read
arrives in time, the command SHALL fail with the error code
`server_unreachable`. This holds for `wtctl server status` and `wtctl server
stop` as well, because neither can then tell whether a server is running.

#### Scenario: Something else answers on the socket
- **WHEN** `wtctl server status` is run and whatever listens on the socket
  closes the connection without answering
- **THEN** the command fails with the error code `server_unreachable`
