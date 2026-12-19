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

### Requirement: The start command
`wtctl server start` SHALL start a server that is detached from the
terminal, and SHALL return once that server answers. When a server of the
same version is already running, it SHALL change nothing and succeed. In
JSON, `data` SHALL hold the boolean `started`, which is `false` when a
server was already running.

#### Scenario: No server is running
- **WHEN** `wtctl server start --json` is run and no server is running
- **THEN** `data.started` is `true`
- **AND** `wtctl server status` reports a running server

#### Scenario: A server is already running
- **WHEN** `wtctl server start --json` is run while a server of the same
  version is running
- **THEN** `data.started` is `false`
- **AND** the running server is left untouched

#### Scenario: A server of another version is running
- **WHEN** `wtctl server start` is run while a server of another version is
  running
- **THEN** the command fails with the error code `version_mismatch`
- **AND** the running server is left untouched

#### Scenario: The server cannot start
- **WHEN** `wtctl server start` is run and the server it starts cannot
  create its socket
- **THEN** the command fails with the error code `server_start_failed`
- **AND** the message names the log file
- **AND** the server it started is not left running

#### Scenario: The running server is stopping
- **WHEN** `wtctl server start --json` is run while a server of the same
  version is stopping
- **THEN** the command waits until that server has exited, and starts a new one
- **AND** `data.started` is `true`

### Requirement: The restart command
`wtctl server restart` SHALL stop a running server of any version, and SHALL
then start one as `wtctl server start` does. When no server is running, it
SHALL only start one. In JSON, `data` SHALL hold the booleans `stopped` and
`started`.

#### Scenario: A server is running
- **WHEN** `wtctl server restart --json` is run while a server is running
- **THEN** `data.stopped` and `data.started` are both `true`
- **AND** `wtctl server status` reports a running server

#### Scenario: A server of another version is running
- **WHEN** `wtctl server restart` of version 0.2.0 is run while a server of
  version 0.1.0 is running
- **THEN** `wtctl server status` reports a running server of version 0.2.0

#### Scenario: No server is running
- **WHEN** `wtctl server restart --json` is run and no server is running
- **THEN** `data.stopped` is `false` and `data.started` is `true`

### Requirement: A detached server
A server started by `wtctl server start` SHALL keep running after the
command returns and after the terminal that ran the command is closed. An
interrupt typed in that terminal SHALL NOT reach it. It SHALL NOT keep open
any file that the caller of the command had open. `wtctl server stop` SHALL
stop it as it stops any server.

#### Scenario: The command returns
- **WHEN** `wtctl server start` has returned
- **THEN** the server is still running

#### Scenario: The caller holds a lock on a file
- **WHEN** a script that holds a lock on an open file runs `wtctl server start`
  and then ends
- **THEN** the lock is free, although the server is still running

#### Scenario: The server is stopped
- **WHEN** `wtctl server stop` is run while a detached server is running
- **THEN** the server exits and its socket is gone

### Requirement: A server that lost its socket
A server whose socket was removed or replaced by something else SHALL exit on
its own within 10 seconds, so that a new server can be started. It SHALL NOT
remove what has taken the socket's place.

#### Scenario: The socket is removed
- **WHEN** the socket of a running server is removed, and 10 seconds have
  passed
- **THEN** the server has exited
- **AND** `wtctl server start` starts a new one

#### Scenario: Something else takes the socket's place
- **WHEN** the socket of a running server is replaced by another file
- **THEN** the server exits
- **AND** the other file is still there

### Requirement: The log of a detached server
A detached server SHALL write its log to `server.log` in the state
directory, and only its owner SHALL be able to read the file. Each line that
the server logs SHALL start with the time in UTC. A server that cannot start
SHALL end with its error in the form every failed command prints, which
carries no time. When the file is larger than 1 MiB as a
server starts, it SHALL first be renamed to `server.log.old`, replacing any
earlier file of that name.

#### Scenario: A server is started
- **WHEN** `wtctl server start` has returned
- **THEN** `server.log` in the state directory says that the server is
  listening
- **AND** only the owner can read the file

#### Scenario: The server cannot start
- **WHEN** `wtctl server start` has failed because the server it started could
  not create its socket
- **THEN** `server.log` holds a line that starts with
  `error[server_start_failed]: `

#### Scenario: The log has grown large
- **WHEN** `wtctl server start` is run and `server.log` is larger than 1 MiB
- **THEN** the old content is in `server.log.old`
- **AND** `server.log` holds only the lines of the new server
