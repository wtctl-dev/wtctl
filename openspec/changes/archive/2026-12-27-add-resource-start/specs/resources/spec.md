# resources Specification Delta

## MODIFIED Requirements

### Requirement: A resource that is as it should be
When a resource is ready and its settings are the same as when it was created, `attach` SHALL keep it and
its data, and SHALL make sure that it runs.

#### Scenario: Attach is run twice
- **WHEN** an environment has a ready resource, and `attach` is run again
- **THEN** nothing is created or removed, and its data is as before

#### Scenario: It has stopped
- **WHEN** a ready resource has stopped, and `attach` is run
- **THEN** it runs again with its data
- **AND** its `action` in the output is `kept`

## ADDED Requirements

### Requirement: A resource that cannot be started
When a ready resource does not run and cannot be started, `attach` SHALL fail with the error code
`resource_failed`, and SHALL name the resource and the reason. The resource SHALL stay ready, and the next
`attach` SHALL try again.

#### Scenario: Starting fails once
- **WHEN** a ready resource has stopped, starting it fails, and `attach` is run again after the cause is gone
- **THEN** the first `attach` fails and names the resource
- **AND** the second succeeds, and the data is as before

#### Scenario: One that comes later
- **WHEN** the resource `dev` uses `pg`, and `pg` has stopped and cannot be started
- **THEN** `attach` fails, and does nothing with `dev`

### Requirement: Files of the worktree
A resource SHALL be created, started and renewed with the files that its namespace has in the worktree in
which the command is run. Removing it SHALL NOT need the worktree.

#### Scenario: The worktree was moved
- **WHEN** a worktree with a ready resource that uses a file of it is moved, and `attach` is run there
- **THEN** the resource uses the file in the new place

#### Scenario: The worktree is gone
- **WHEN** the folder of a worktree with such a resource is deleted, and `wtctl cleanup --yes` is run with the
  ID of its environment
- **THEN** the resource is removed

### Requirement: A resource whose namespace is gone
When `rotate` would have to renew a resource whose namespace the config no longer has, it SHALL replace nothing,
fail with the error code `resource_failed` and name `wtctl attach`.

#### Scenario: Rotate before attach
- **WHEN** the namespace of a resource is taken out of the config, and `wtctl rotate --all` is run before
  `wtctl attach`
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`
- **AND** every generated value is the same as before
