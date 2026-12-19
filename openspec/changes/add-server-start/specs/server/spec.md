# Spec Delta

## ADDED Requirements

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
