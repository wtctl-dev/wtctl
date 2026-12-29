# resources Specification Delta

## ADDED Requirements

### Requirement: A resource inside another one
A resource whose settings take its place from a resource that can stop is inside of that one, such as a database on a
server in a container. When it cannot be removed, and the other one is removed too, `detach`, `cleanup` and `attach` SHALL
go on without a warning about it, because it goes with the other one.

#### Scenario: A database on a server that has stopped
- **WHEN** an environment has a database on a server in a container, it is suspended, and `wtctl detach --yes` is run
- **THEN** the container and its volume are gone, and there is no warning

#### Scenario: Both leave the config
- **WHEN** the same environment is suspended, both are taken out of the config, and `wtctl attach` is run
- **THEN** it succeeds, and the container and its volume are gone

## MODIFIED Requirements

### Requirement: A resource that cannot be removed
When `detach` or `cleanup` cannot remove a resource, it SHALL go on with the others, drop
the environment and succeed. It SHALL warn, and SHALL name the resource, where it is and
the reason, unless the resource goes with another one that it is inside of. The server
SHALL keep nothing of it. A kind that this wtctl does not know SHALL count as a resource
that cannot be removed.

#### Scenario: One of two
- **WHEN** an environment has two resources, the first cannot be removed, and
  `wtctl detach` is run
- **THEN** the command succeeds, and the second resource and the environment are gone
- **AND** a line on standard error names the first and the reason
