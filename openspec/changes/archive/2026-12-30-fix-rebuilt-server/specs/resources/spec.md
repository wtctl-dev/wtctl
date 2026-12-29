# resources Specification Delta

## ADDED Requirements

### Requirement: A resource inside one that is removed
When `attach` removes a resource that can stop, because its settings have changed or the config no longer has it, it SHALL also
remove every resource that is inside of it, and SHALL create each of these again that the config still has. This SHALL hold when
the settings of the inner resource are the same, and when that one is unfinished. Whether a resource is inside of another one SHALL
follow from where it was created.

#### Scenario: A port is added to the server
- **WHEN** the database `dev` is on a server in the Compose resource `stack`, a port is added to `ports` of `stack`, and
  `wtctl attach` is run
- **THEN** the command succeeds, and `dev` is an empty database on the new server

#### Scenario: The server keeps its data in a folder
- **WHEN** the server in `stack` keeps its data in a folder of the worktree, the environment is suspended, a setting of `stack` is
  changed, and `wtctl attach` is run
- **THEN** `dev` is an empty database on the new server

#### Scenario: One database takes its address from another
- **WHEN** `dev` is on a server in `stack`, `test` takes its server from `dev`, a setting of `stack` is changed, and `wtctl attach`
  is run
- **THEN** `stack`, `dev` and `test` are rebuilt

#### Scenario: The database moves to another server
- **WHEN** the same `stack` is taken out of the config, `dev` gets a server that wtctl does not run, `test` is as before, and
  `wtctl attach` is run
- **THEN** both databases are on that server, and `stack` is gone

#### Scenario: A server that wtctl does not run
- **WHEN** `dev` is on a server that wtctl does not run, `test` takes its server from `dev`, a setting of `dev` is changed, and
  `wtctl attach` is run
- **THEN** `dev` is rebuilt, and `test` keeps its data

#### Scenario: Attach is cut short
- **WHEN** a setting of `stack` is changed, `wtctl attach` removes `dev` and `stack` and fails to create `stack`, the cause is gone,
  and `wtctl attach` is run again
- **THEN** the command succeeds, and both are ready

#### Scenario: The hooks
- **WHEN** `after-create` of the namespace of `dev` migrates the database, a setting of `stack` is changed, and `wtctl attach` is run
- **THEN** `after-create` runs again, after `dev` was created

### Requirement: Why a resource inside another one is new
When `attach` has rebuilt a resource because of the one that it was inside of, the output SHALL say that it is new, without what it
held before, and SHALL name the other one as the reason. In JSON, its `action` SHALL be `rebuilt`.

#### Scenario: The reason
- **WHEN** a setting of `stack` is changed, `dev` is inside of it, and `wtctl attach` is run
- **THEN** the output says that `dev` was created from scratch, and names `stack` as the reason

#### Scenario: Attach fails after the removal
- **WHEN** the same is run, and `stack` cannot be created
- **THEN** a warning says that `dev` was removed, and names `stack` as the reason

## MODIFIED Requirements

### Requirement: A resource that is as it should be
When a resource is ready and its settings are the same as when it was created, `attach` SHALL keep it and
its data, and SHALL make sure that it runs, unless it is inside of a resource that `attach` removes.

#### Scenario: Attach is run twice
- **WHEN** an environment has a ready resource, and `attach` is run again
- **THEN** nothing is created or removed, and its data is as before

#### Scenario: It has stopped
- **WHEN** a ready resource has stopped, and `attach` is run
- **THEN** it runs again with its data
- **AND** its `action` in the output is `kept`

### Requirement: Going on after an interruption
When a resource is unfinished and its settings are the same, `attach` SHALL finish it, unless it is inside of a resource
that `attach` removes. It SHALL succeed whichever part of the resource was there already. It SHALL finish what
was recorded, and SHALL NOT decide anew where the resource goes.

#### Scenario: Killed half-way
- **WHEN** `attach` is killed while it creates the second of three resources, and is run
  again
- **THEN** the first is left alone, and the second and the third are ready

#### Scenario: From another shell
- **WHEN** `attach` is killed while it creates a resource, and is run again from a shell
  in which the program would reach another server
- **THEN** the resource is finished on the server on which it was begun

#### Scenario: A password is corrected
- **WHEN** a resource cannot be created because the value of `${vault.PG_ADMIN}` is wrong,
  the right one is stored, and `attach` is run again
- **THEN** the resource is created with the right one
