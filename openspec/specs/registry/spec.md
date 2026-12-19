# registry Specification

## Purpose

The server's durable record. This capability covers where the record is
kept, who may open it, how its layout changes between releases, and what
survives a crash. What is recorded belongs to the capability that records
it.

## Requirements

### Requirement: One database per user
The server SHALL keep its records in one database file, `wtctl.db` in the
state directory, and SHALL create it the first time it starts. Only the
owner of the file SHALL be able to read or write it.

#### Scenario: A server starts for the first time
- **WHEN** a server starts and the state directory holds no database
- **THEN** `wtctl.db` exists in the state directory
- **AND** only its owner can read or write it

#### Scenario: A server starts again
- **WHEN** a server is stopped and another is started
- **THEN** the second server uses the same `wtctl.db`

### Requirement: Only the server opens the database
The CLI SHALL NOT open the database. It SHALL read and change records only
by asking the server.

#### Scenario: A command runs with no server
- **WHEN** `wtctl server status` is run, no server is running, and the state
  directory holds no database
- **THEN** no database has been created

### Requirement: The layout has a version
The database SHALL record the version of its layout as a whole number, and
the first layout is version 1. A server that finds an older layout SHALL
bring it up to date before it answers any request. Each step from one
version to the next SHALL be applied entirely or not at all.

#### Scenario: A new database
- **WHEN** a server creates the database
- **THEN** its layout version is the newest one that server knows

#### Scenario: An older layout
- **WHEN** a server starts on a database whose layout version is lower than
  the newest one it knows
- **THEN** the layout version is the newest one before the server answers
  its first request

#### Scenario: A step fails
- **WHEN** a step from one layout version to the next fails part-way
- **THEN** the database is as it was before that step
- **AND** the server does not start

### Requirement: A newer layout is refused
A server that finds a layout version higher than the newest one it knows
SHALL fail to start with the error code `database_too_new`, and SHALL leave
the database unchanged. The message SHALL name both layout versions.

#### Scenario: The database was changed by a newer wtctl
- **WHEN** `wtctl server` is run on a database whose layout version is
  higher than the newest one it knows
- **THEN** the command fails with the error code `database_too_new`
- **AND** the database is unchanged

### Requirement: Changes are atomic and durable
Every change to the database SHALL be applied entirely or not at all. The
server SHALL answer a request only once the change it made is safely on
disk, so that a crash or a restart of the server loses no change it has
answered for.

#### Scenario: A change fails part-way
- **WHEN** a change that writes several records fails after the first
- **THEN** none of its records is in the database

#### Scenario: The server is killed after it answered
- **WHEN** the server is killed after it answered a request that made a
  change, and a server is started again
- **THEN** the change is in the database

### Requirement: A database that cannot be used
When the database cannot be created, opened or read, the server SHALL fail
to start with the error code `server_start_failed`, and the message SHALL
name the file.

#### Scenario: The file is not a database
- **WHEN** `wtctl server` is run and `wtctl.db` holds something that is not
  a database
- **THEN** the command fails with the error code `server_start_failed`
- **AND** the file is unchanged
