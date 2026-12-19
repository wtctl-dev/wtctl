# Spec Delta

## ADDED Requirements

### Requirement: Turning auto-start on
`wtctl server auto-start on` SHALL register the server with the user's
service manager, so that it starts when the user logs in: a systemd user
service on Linux, and a launchd agent on macOS. When the command returns, a
server SHALL be running under that service manager, in place of any server
that was started by hand. Running the command again SHALL succeed. In JSON,
`data` SHALL hold `auto_start` as `true`.

#### Scenario: Auto-start is turned on
- **WHEN** `wtctl server auto-start on --json` is run
- **THEN** `data.auto_start` is `true`
- **AND** `wtctl server status` reports a running server

#### Scenario: The user logs in again
- **WHEN** auto-start is on and the user logs in
- **THEN** a server is running without any wtctl command having been run

#### Scenario: A server was started by hand
- **WHEN** `wtctl server auto-start on` is run while a server started with
  `wtctl server start` is running
- **THEN** that server is stopped
- **AND** a server is running under the service manager

#### Scenario: Auto-start is already on
- **WHEN** `wtctl server auto-start on` is run while auto-start is on
- **THEN** the command succeeds
- **AND** the registration names the wtctl binary that ran the command

### Requirement: Turning auto-start off
`wtctl server auto-start off` SHALL remove the registration, so that no
server starts at login. A server that was running when the command began
SHALL be running when it returns. The command SHALL succeed when auto-start
is already off. It SHALL remove the registration whatever shell of the user
turned auto-start on, even when the two have different environment variables
other than `HOME`. In JSON, `data` SHALL hold `auto_start` as `false`.

#### Scenario: Auto-start is turned off
- **WHEN** `wtctl server auto-start off --json` is run while auto-start is
  on and a server is running
- **THEN** `data.auto_start` is `false`
- **AND** `wtctl server status` reports a running server
- **AND** no server starts at the next login

#### Scenario: Auto-start is already off
- **WHEN** `wtctl server auto-start off` is run while auto-start is off
- **THEN** the command succeeds and changes nothing

### Requirement: One change to auto-start at a time
When several `wtctl server auto-start on` and `off` commands run at the same
time, they SHALL take effect one after another.

#### Scenario: Two commands turn auto-start on
- **WHEN** `wtctl server auto-start on` is run twice at the same time
- **THEN** both commands succeed
- **AND** `wtctl server auto-start` reports that auto-start is on

### Requirement: Reporting auto-start
`wtctl server auto-start`, with no argument, SHALL report whether auto-start
is on, and SHALL change nothing. In JSON, `data` SHALL hold the boolean
`auto_start`. `wtctl server status` SHALL hold the same boolean in its
`data`, whether or not a server is running.

#### Scenario: Auto-start is off
- **WHEN** `wtctl server auto-start --json` is run and auto-start was never
  turned on
- **THEN** `data.auto_start` is `false`

#### Scenario: Status reports it
- **WHEN** `wtctl server status --json` is run while auto-start is on
- **THEN** `data.auto_start` is `true`

### Requirement: A supervised server
While auto-start is on, the service manager SHALL start the server again
when it exits with a failure, and SHALL NOT start it again after
`wtctl server stop`, even when the server had just failed and was about to be
started again.

#### Scenario: The server crashes
- **WHEN** auto-start is on and the server is killed
- **THEN** a server is running again without any wtctl command having been
  run

#### Scenario: The server is stopped on purpose
- **WHEN** auto-start is on and `wtctl server stop` is run
- **THEN** no server is running until the next `wtctl server start` or the
  next login

#### Scenario: The server is stopped right after a crash
- **WHEN** auto-start is on, the server has crashed, and `wtctl server stop`
  is run before the service manager has started it again
- **THEN** no server is running until the next `wtctl server start` or the
  next login

### Requirement: Starting a supervised server
While auto-start is on, `wtctl server start` and `wtctl server restart` SHALL
start the server under the service manager. When the service manager cannot
be reached, both SHALL fail with the error code `auto_start_unavailable`,
SHALL NOT start a server outside it, and SHALL leave a running server
running.

#### Scenario: The server is started again
- **WHEN** auto-start is on, the server was stopped, and `wtctl server
  start` is run
- **THEN** a server is running under the service manager

#### Scenario: The service manager cannot be reached
- **WHEN** auto-start is on, the service manager cannot be reached, and
  `wtctl server start` is run
- **THEN** the command fails with the error code `auto_start_unavailable`
- **AND** no server has been started

### Requirement: A registration of another program
While auto-start is on, `wtctl server restart`, and `wtctl server start` when
no server is running, SHALL fail with the error code `auto_start_failed` when
the registration names another wtctl program, or other directories, than the
command itself uses. They SHALL leave a running server running, and the
message SHALL say to run `wtctl server auto-start on`.

#### Scenario: wtctl was upgraded at another path
- **WHEN** auto-start was turned on by one wtctl program, and `wtctl server
  restart` is run with another one
- **THEN** the command fails with the error code `auto_start_failed`
- **AND** the running server is left untouched

#### Scenario: The shell has other directories
- **WHEN** auto-start is on, and `wtctl server start` is run with
  `XDG_STATE_HOME` set to another directory
- **THEN** the command fails with the error code `auto_start_failed`

### Requirement: The registered server uses the same directories
The registration SHALL carry the directory settings that were in force when
`wtctl server auto-start on` was run, so that the server the service manager
starts uses the same state and runtime directories as the CLI. It SHALL
write its log to `server.log` in the state directory.

#### Scenario: A directory variable was set
- **WHEN** `wtctl server auto-start on` is run with `XDG_STATE_HOME` set to
  `/data/state`
- **THEN** the server the service manager starts keeps its state in
  `/data/state/wtctl`

### Requirement: No service manager
When the system has no service manager that wtctl can register with,
`wtctl server auto-start on` SHALL fail with the error code
`auto_start_unavailable`. The message SHALL say to start the server with
`wtctl server start`. Nothing SHALL be left registered.

#### Scenario: A Linux system without a systemd user manager
- **WHEN** `wtctl server auto-start on` is run and no systemd user manager
  can be reached
- **THEN** the command fails with the error code `auto_start_unavailable`
- **AND** `wtctl server auto-start` reports that auto-start is off

### Requirement: A service manager that refuses
When the service manager can be reached but refuses to register, start or
remove the server, the command SHALL fail with the error code
`auto_start_failed`, and the message SHALL hold what the service manager
said. `wtctl server auto-start on` and `off` SHALL then put back the
registration that was there before, and a server SHALL be running if one was.
When something could not be put back, the message SHALL say so.

#### Scenario: The registration is refused
- **WHEN** `wtctl server auto-start on` is run and the service manager
  refuses the registration
- **THEN** the command fails with the error code `auto_start_failed`
- **AND** the message holds the service manager's own words

#### Scenario: A server was running
- **WHEN** a server is running, `wtctl server auto-start on` is run, and the
  service manager refuses the registration
- **THEN** `wtctl server status` reports a running server
- **AND** `wtctl server auto-start` reports what it did before

## MODIFIED Requirements

### Requirement: A server that lost its socket
A server whose socket was removed or replaced by something else SHALL exit on
its own within 10 seconds, so that a new server can be started. It SHALL fail
with the error code `server_socket_lost`, so that a service manager starts it
again. It SHALL NOT remove what has taken the socket's place.

#### Scenario: The socket is removed
- **WHEN** the socket of a running server is removed, and 10 seconds have
  passed
- **THEN** the server has exited with the error code `server_socket_lost`
- **AND** `wtctl server start` starts a new one

#### Scenario: Something else takes the socket's place
- **WHEN** the socket of a running server is replaced by another file
- **THEN** the server exits
- **AND** the other file is still there

#### Scenario: The socket is removed while auto-start is on
- **WHEN** auto-start is on, the socket of the running server is removed, and
  10 seconds have passed
- **THEN** a server is running again without any wtctl command having been
  run
