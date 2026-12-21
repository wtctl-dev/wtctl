# resources Specification

## Purpose

What an environment owns outside of wtctl, such as a database: how it is recorded,
created, rebuilt, removed and reported. What one kind of resource is and does
belongs to the capability of that kind.

## Requirements

### Requirement: Recorded before it is created
The server SHALL record a resource as unfinished before anything of it is created,
and SHALL call it ready only when a command reports that it is. The record SHALL
stay until the resource or its environment is removed.

#### Scenario: A command is killed half-way
- **WHEN** a resource is recorded, the command that creates it is killed, and the
  server is started again
- **THEN** the server has the record, and the resource is unfinished

#### Scenario: A resource is created
- **WHEN** a resource is recorded, and the command reports that it was created
- **THEN** the resource is ready, also after the server is started again

### Requirement: What tells resources apart
The namespace and the name together SHALL tell a resource from all others of its
environment. Recording one that is there SHALL take the place of its record.

#### Scenario: The same name in two namespaces
- **WHEN** `api` and `web` each have a resource `dev` in one environment
- **THEN** the server has two records

#### Scenario: Recorded again
- **WHEN** the resource `dev` of `api` is recorded with other settings
- **THEN** the server has one record of it, with the new settings

### Requirement: What a record holds
A record SHALL hold enough to find the resource and remove it without the config of
the project. It SHALL also hold the kind, a hash of the settings, and which other
resources and which generated values the resource uses.

#### Scenario: The worktree is gone
- **WHEN** a resource is recorded, and the folder of its worktree is deleted
- **THEN** the server gives everything that is needed to remove the resource

### Requirement: Values made for a resource
The server SHALL make the values that a resource asks for in the step that records
it, with the generators there are for variables. It SHALL do both or neither. A value
SHALL stay the same when the resource is recorded again, unless it cannot be
decrypted or its generator is another one.

#### Scenario: The request is sent again
- **WHEN** a resource that asks for a password is recorded twice
- **THEN** both answers hold the same password

#### Scenario: No port is free
- **WHEN** a resource asks for a port, and there is none to give
- **THEN** the resource is not recorded

#### Scenario: A port of a variable
- **WHEN** a variable and a resource each ask for a port
- **THEN** the two ports are different, in one environment and in two

### Requirement: The secrets of a resource
A secret of a resource SHALL be a secret value of the vault, whether the server made
it or a command supplied it. A record SHALL name it and SHALL NOT hold it.

#### Scenario: Somebody gets the database
- **WHEN** a resource has a password, and the file `wtctl.db` is searched for it
- **THEN** it is not found

#### Scenario: The key was lost
- **WHEN** a resource has a password, and the server is started without its key
- **THEN** the server gives the record, and says that the password cannot be
  decrypted

### Requirement: Nothing stays of a removed resource
When a command reports that a resource is removed, the server SHALL delete its record
together with its values, and its ports SHALL be free. It SHALL succeed too when there
is no such record.

#### Scenario: Reported twice
- **WHEN** a command reports twice that `api.dev` is removed
- **THEN** both succeed
- **AND** the database holds nothing of the resource

### Requirement: No resource is forgotten
The server SHALL remove an environment only when the request names every resource that
is recorded for it. Otherwise it SHALL change nothing, and SHALL say so.

#### Scenario: A resource that the caller does not know
- **WHEN** a command read the resources of an environment, another command records
  one more, and the first asks to remove the environment
- **THEN** the environment and all of its records are there as before

### Requirement: An environment that is gone
Recording a resource of an environment that the server does not know SHALL fail and
record nothing. A command that reports a resource as ready SHALL be told when there is
no record of it.

#### Scenario: The environment is removed meanwhile
- **WHEN** a resource is recorded, its environment is removed, and the command
  reports that the resource was created
- **THEN** the answer says that there is no such record
