# compose Specification Delta

## ADDED Requirements

### Requirement: Stopping the services
Suspending an environment SHALL stop every container of the resource, and SHALL keep its containers, networks and volumes.
It SHALL need neither the Compose file nor the worktree, and SHALL succeed when nothing runs or nothing is there. Each
container SHALL get the time to end that Compose gives it.

#### Scenario: Data in a volume
- **WHEN** a row is written to a database of the resource, the environment is suspended, and `wtctl attach` is run
- **THEN** the row is there, and every port is the same as before

#### Scenario: The containers were deleted
- **WHEN** the environment is suspended, `docker container prune` deletes its containers, and `wtctl attach` is run
- **THEN** the services run again, with the data of their volumes

#### Scenario: The developer's own project
- **WHEN** the developer has started the same file with `docker compose up`, and the environment is suspended
- **THEN** the containers of the developer still run

### Requirement: Resuming the services
When `exec`, `shell`, `rotate` or `detach` resumes an environment, the containers of the services in the Compose file SHALL start
as they were. Resuming SHALL replace and remove no container, also after a change of the file, and SHALL build no image that is
there. A container that is missing SHALL be created. The command SHALL wait for the services, and fail, as `attach` does.

#### Scenario: Another image
- **WHEN** an environment is suspended, the file names another image for a service, and `wtctl exec` is run
- **THEN** the service runs in the same container as before
- **AND** the next `wtctl attach` replaces it

#### Scenario: A service that is no longer in the file
- **WHEN** an environment is suspended, a service is taken out of the file, and `wtctl exec` is run
- **THEN** the other services run, and the container of that one is there, but does not run
- **AND** the next `wtctl attach` removes it

#### Scenario: Deleted before exec
- **WHEN** the environment is suspended, `docker container prune` deletes its containers, and `wtctl exec` runs a program
  that reads the database
- **THEN** the program finds the data of the volume, at the same port

#### Scenario: Services without data
- **WHEN** no service of the resource has a volume, the environment is suspended, `docker container prune` deletes its
  containers, and `wtctl exec` or `wtctl attach` is run
- **THEN** the services run again

## MODIFIED Requirements

### Requirement: Services that are gone
When the engine has no container and no volume of a ready resource any more, and its services keep data in a volume,
`attach` SHALL fail with the error code `resource_failed` and create nothing for it. The message SHALL name `wtctl detach`
and `wtctl attach`, which start afresh. A volume that only the image of a service asks for SHALL count too, and so SHALL an
image that the engine does not have. Services that keep no data in a volume SHALL be created again.

#### Scenario: Deleted by hand
- **WHEN** the containers and volumes of the environment were deleted with `docker compose down --volumes`, and
  `wtctl attach` is run
- **THEN** the command fails, and the engine has no new volume

#### Scenario: Nothing to lose
- **WHEN** no service of the resource has a volume, its containers were deleted, and `wtctl attach` is run
- **THEN** the services run again
