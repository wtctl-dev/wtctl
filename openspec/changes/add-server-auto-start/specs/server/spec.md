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
is already off. In JSON, `data` SHALL hold `auto_start` as `false`.

#### Scenario: Auto-start is turned off
- **WHEN** `wtctl server auto-start off --json` is run while auto-start is
  on and a server is running
- **THEN** `data.auto_start` is `false`
- **AND** `wtctl server status` reports a running server
- **AND** no server starts at the next login

#### Scenario: Auto-start is already off
- **WHEN** `wtctl server auto-start off` is run while auto-start is off
- **THEN** the command succeeds and changes nothing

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
`wtctl server stop`. `wtctl server start` and `wtctl server restart` SHALL
start the server under the service manager. When the service manager cannot
be reached, both SHALL fail with the error code `auto_start_unavailable`,
SHALL NOT start a server outside it, and SHALL leave a running server
running.

#### Scenario: The server crashes
- **WHEN** auto-start is on and the server is killed
- **THEN** a server is running again without any wtctl command having been
  run

#### Scenario: The server is stopped on purpose
- **WHEN** auto-start is on and `wtctl server stop` is run
- **THEN** no server is running until the next `wtctl server start` or the
  next login

#### Scenario: The server is started again
- **WHEN** auto-start is on, the server was stopped, and `wtctl server
  start` is run
- **THEN** a server is running under the service manager

#### Scenario: The service manager cannot be reached
- **WHEN** auto-start is on, the service manager cannot be reached, and
  `wtctl server start` is run
- **THEN** the command fails with the error code `auto_start_unavailable`
- **AND** no server has been started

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
said.

#### Scenario: The registration is refused
- **WHEN** `wtctl server auto-start on` is run and the service manager
  refuses the registration
- **THEN** the command fails with the error code `auto_start_failed`
- **AND** the message holds the service manager's own words
