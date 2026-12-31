# server Specification Delta

## ADDED Requirements

### Requirement: A server that exits before it answers
When the server closes the connection of a command without an answer, or the connection breaks, the command SHALL send its request again,
up to twice. When no server is running by then, it SHALL do what it does without a server. When there is still no answer after the third
time, it SHALL fail with the error code `server_unreachable`. This SHALL be the same on Linux and macOS.

#### Scenario: Another server is there
- **WHEN** the server exits after it has read the request of `wtctl vault remove`, and another one answers on the same socket
- **THEN** the command succeeds

#### Scenario: What was rotated is named
- **WHEN** the config no longer has a value, `wtctl rotate --all` is run, and the server exits after it has removed the value and before it
  answers, and another one answers on the same socket
- **THEN** the output names the value as removed

#### Scenario: No server is there any more
- **WHEN** the server is killed while the connection of `wtctl server status` waits to be accepted
- **THEN** the command reports that no server is running

### Requirement: How soon a supervised server is back
While auto-start is on, the time since the server was last started SHALL NOT delay `wtctl server start` or `wtctl server restart` by more
than about one second. On macOS, the same SHALL hold when launchd starts a server again that has failed.

#### Scenario: Two restarts in a row
- **WHEN** auto-start is on, and `wtctl server restart` is run twice in a row with no other command running
- **THEN** the second one returns within 3 seconds

## MODIFIED Requirements

### Requirement: Only the owner can use the socket
The server SHALL create its directories and its socket so that only their
owner can use them. It SHALL check the user ID of every caller, and SHALL
close the connection of any other user, root included, without answering. It
SHALL do the same when it cannot tell the user. Its log SHALL NOT call a
caller another user because the caller is already gone. It SHALL open no
network port.

#### Scenario: The files are closed to other users
- **WHEN** a server is running
- **THEN** only the owner can enter the directory that holds the socket
- **AND** only the owner can read or write the socket

#### Scenario: Another user connects
- **WHEN** a process of another user connects to the socket
- **THEN** the server closes the connection without answering

#### Scenario: A command is interrupted
- **WHEN** a command of the owner connects, and ends before the server has accepted the connection
- **THEN** the log says nothing of another user
