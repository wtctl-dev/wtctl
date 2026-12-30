# server Specification Delta

## ADDED Requirements

### Requirement: A program that is replaced while a command waits
`wtctl server start`, `wtctl server restart` and `wtctl server auto-start` SHALL use the path that their program had when the command
began. When another file has taken its place there since, they SHALL start that one.

#### Scenario: An upgrade during a restart
- **WHEN** `wtctl server restart` waits for the old server to exit, and the file of wtctl is replaced by another one of the same version
- **THEN** the command succeeds, and `wtctl server status` reports a running server

#### Scenario: An upgrade during a restart with auto-start on
- **WHEN** the same happens while auto-start is on, and the registration names the path of wtctl
- **THEN** the command succeeds, and a server is running under the service manager

#### Scenario: An upgrade to another version
- **WHEN** `wtctl server restart` waits for the old server to exit, and wtctl is replaced by another version
- **THEN** the command fails with the error code `version_mismatch`
- **AND** a server of the new version is running

#### Scenario: An upgrade to another version while auto-start is turned off
- **WHEN** `wtctl server auto-start off` waits for the server to exit, and wtctl is replaced by another version
- **THEN** the command succeeds, and auto-start is off
- **AND** a server of the new version is running
