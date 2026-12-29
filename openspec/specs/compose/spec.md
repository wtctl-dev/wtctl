# compose Specification

## Purpose

Services that a Compose file of the project describes, such as a database or a cache: how each environment
gets its own, what an app learns of them, how they are kept running, and what is removed again.

## Requirements

### Requirement: A Compose project for each environment
A resource of the kind `compose` SHALL be a Compose project of its own in each environment, with its own
containers, networks and volumes. wtctl SHALL NOT change the Compose file, and SHALL NOT touch a Compose
project that it did not create.

#### Scenario: Two worktrees
- **WHEN** the Compose file has a database at the host port 5432, two worktrees are attached, and a table is
  created in the database of the first
- **THEN** both databases run, and that of the second does not have the table

#### Scenario: The developer's own project
- **WHEN** the developer has started the same file with `docker compose up`, and a worktree is attached and
  detached
- **THEN** the containers and volumes of the developer are as before

### Requirement: The Compose file
The setting `file` SHALL name one Compose file, from the folder of the namespace. It SHALL be required. The file
SHALL be that of the worktree. Paths in it SHALL mean what they mean to `docker compose`. No other file SHALL be
read unless this one includes it, not even a `compose.override.yaml`.

#### Scenario: A branch changes the file
- **WHEN** a branch adds a service to the Compose file, and `wtctl attach` is run in its worktree
- **THEN** the service runs in that environment, and in no other

#### Scenario: A folder of the worktree
- **WHEN** a service mounts `./init`, and two worktrees are attached
- **THEN** each has the `init` of its own worktree

#### Scenario: Two files
- **WHEN** `file` names a Compose file that includes `compose.yaml` and `compose.override.yaml` together
- **THEN** both count, and the ports are still those that wtctl picked

#### Scenario: No such file
- **WHEN** the worktree does not have the file, and `wtctl attach` is run
- **THEN** the command fails with the error code `resource_failed`, and the message names the file

### Requirement: Ports
Each entry of `ports` SHALL have a name with the form of a resource name, and SHALL hold `service` and `port`, the
port inside the container. The server SHALL pick a port of the host for it that no other environment has, and it
SHALL be reachable only from this machine. A port that the file publishes and `ports` does not name SHALL NOT be
published.

#### Scenario: A named port
- **WHEN** `ports` holds `db: { service: postgres, port: 5432 }`, and the file publishes `5432:5432`
- **THEN** the database answers at the port that `${resource.stack.ports.db}` holds
- **AND** wtctl does not publish it at the port 5432

#### Scenario: A port that the file does not publish
- **WHEN** `ports` names the port 5432 of `postgres`, and the file publishes none
- **THEN** the database answers at the port that wtctl picked

#### Scenario: A port that a branch adds
- **WHEN** a branch adds a service that publishes the port 9229, and `ports` does not name it
- **THEN** `attach` succeeds in two worktrees of that branch, and the port is not published

#### Scenario: A service that is not there
- **WHEN** `ports` names a service that the file does not have
- **THEN** `attach` fails with the error code `resource_failed`, and the message names the service

### Requirement: Names that the file fixes
A name that the file gives to a container, a network or a volume SHALL NOT be used, and neither SHALL the name of
an image that it builds. A network or a volume that the file calls external SHALL be used as it is, and SHALL NOT be
removed.

#### Scenario: A fixed container name
- **WHEN** a service has `container_name: shop-db`, and two worktrees are attached
- **THEN** both containers run

#### Scenario: A fixed volume name
- **WHEN** the file gives a volume the name `shop-data`, and the developer has a volume of that name
- **THEN** the environment has another volume, and `shop-data` is as before after `wtctl detach --yes`

#### Scenario: An external volume
- **WHEN** a service uses an external volume, and `wtctl detach --yes` is run
- **THEN** the volume is there with its data

### Requirement: Which services
Without `services`, those services SHALL run that `docker compose up` would start. With it, only the services that
it lists SHALL run, and those that they depend on.

#### Scenario: The app is in the file too
- **WHEN** the file has `web`, `postgres` and `redis`, which do not depend on each other, and `services` is
  `[postgres, redis]`
- **THEN** there is no container of `web`

### Requirement: Values for the Compose file
The variables in the Compose file SHALL have the values that the shell has, and those of the `.env` that Compose
reads where the shell has none. `environment` MAY hold further ones, which SHALL count more than both. They MAY
hold references. Each value of `environment` SHALL be treated as a secret.

#### Scenario: The shell
- **WHEN** the file holds `${PG_VERSION}`, and `PG_VERSION=16 wtctl attach` is run
- **THEN** the value is `16`

#### Scenario: A copied .env
- **WHEN** the file holds `${PG_VERSION}`, `copy` selects `.env`, that of the main checkout has the value, and
  `wtctl attach` is run in a new worktree
- **THEN** the service has the value

#### Scenario: A value of wtctl
- **WHEN** `environment` holds `API_KEY: ${vault.API_KEY}`, and the shell has another `API_KEY`
- **THEN** the service has the value of the vault

#### Scenario: A value that Compose needs is missing
- **WHEN** the file holds `${PG_VERSION:?}`, and nothing has the value
- **THEN** `attach` fails with the error code `resource_failed`, and the message names `PG_VERSION`

### Requirement: Running in the background
`attach` SHALL succeed only when every service runs, and is healthy where it has a health check. A service without one
SHALL still run two seconds later, without having been started again. The services SHALL run on after the command.

#### Scenario: A health check
- **WHEN** a database takes a while to start, its service has a health check, and
  `wtctl attach && wtctl exec npm run migrate` is run
- **THEN** the database accepts connections when the migration starts

### Requirement: A service that does not start
When a service does not run or is not healthy, `attach` SHALL fail with the error code `resource_failed`. The
message SHALL name the service and the command that shows its logs, and SHALL hold no line of the logs. The
containers SHALL stay, and the next `attach` SHALL try again.

#### Scenario: A database without a password
- **WHEN** a service ends at once because a value is missing, and `wtctl attach` is run
- **THEN** the message names the service and a `docker compose` command with `logs`
- **AND** that command shows why it ended

#### Scenario: A service that is started again and again
- **WHEN** the same service has `restart: always` and no health check, and `wtctl attach` is run
- **THEN** the command fails in the same way

### Requirement: Attaching again
In an environment that has the resource, `attach` SHALL start the services that have stopped, and SHALL apply what
has changed in the Compose file and in the values for it. The volumes SHALL keep their data. A service that is no
longer in the file SHALL be removed.

#### Scenario: The machine was restarted
- **WHEN** the containers have stopped, and `wtctl attach` is run
- **THEN** they run with the same ports and data

#### Scenario: Another image
- **WHEN** the file names another version of the image of one service, and `wtctl attach` is run
- **THEN** that service runs with the new image, and its volume has the same data
- **AND** the containers of the other services are the same as before

#### Scenario: Another value
- **WHEN** `environment` holds `API_KEY: ${shell.API_KEY}`, and `wtctl attach` is run in a shell with another
  `API_KEY` than before
- **THEN** the service has the new value, and its volume has the same data

#### Scenario: Nothing has changed
- **WHEN** `wtctl attach` is run twice
- **THEN** the containers after the second are those of the first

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

### Requirement: New values
When a generated value that the resource uses is replaced, the services that use it SHALL be created again with the
new one, and the volumes SHALL keep their data. The documentation SHALL say that some images read a password only
when their volume is empty.

#### Scenario: Rotate
- **WHEN** `environment` holds a generated value, and `wtctl rotate` is run
- **THEN** the service has the new value, and its volume has the same data

### Requirement: What is checked first
`attach` SHALL fail with the error code `resource_failed` before it creates a resource when Docker Compose is not
installed, is older than 2.26.0 or is another program, or when the engine cannot be reached. The message SHALL say
which it is.

#### Scenario: Docker does not run
- **WHEN** Docker is installed and does not run, and `wtctl attach` is run in a worktree that is not attached
- **THEN** the command fails, and the message names the address of the engine
- **AND** the worktree is not attached

### Requirement: What the outputs hold
The outputs SHALL be `ports.<name>` for each entry of `ports`, with the port of the host, and `PROJECT`, the name of
the Compose project.

#### Scenario: The logs of this worktree
- **WHEN** the variable `COMPOSE_PROJECT_NAME` holds `${resource.stack.PROJECT}`, and `wtctl exec docker compose
  logs` is run in one of two attached worktrees
- **THEN** the output has the logs of that environment and none of the other

### Requirement: The engine is remembered
Until the resource is removed, every command SHALL look for it on the engine on which it was created, whatever the
shell or Docker's settings say since.

#### Scenario: Cleanup in another shell
- **WHEN** a worktree was attached with `DOCKER_HOST` set, its folder is deleted, and `wtctl cleanup --yes` is run
  with the ID of its environment in a shell without `DOCKER_HOST`
- **THEN** the containers on that engine are gone

### Requirement: Removing the services
Removing the resource SHALL remove its containers, networks and volumes, and the images that were built for it. It
SHALL need neither the Compose file nor the worktree, and SHALL succeed when nothing is there.

#### Scenario: Detach
- **WHEN** `wtctl detach --yes` is run
- **THEN** the engine has no container, network, volume or built image of the environment

#### Scenario: The worktree is gone
- **WHEN** the folder of the worktree is deleted, and `wtctl cleanup --yes` is run with the ID of its environment
- **THEN** the engine has nothing of the environment

#### Scenario: A folder with another Compose file
- **WHEN** `wtctl cleanup --yes` is run in a folder whose Compose file names a volume `shop-data`
- **THEN** `shop-data` is as before

### Requirement: What has to stay
When a volume or a network cannot be removed because a container that wtctl did not create uses it, the command SHALL
go on, and a warning SHALL name it.

#### Scenario: A container of the developer
- **WHEN** the developer has started a container by hand that uses a volume of the environment, and
  `wtctl detach --yes` is run
- **THEN** the command succeeds, and a warning names the volume

### Requirement: Values are not shown
wtctl SHALL NOT pass a value of `environment` as an argument of a program, and SHALL NOT print a secret one in a
message or a warning.

#### Scenario: Compose repeats a value
- **WHEN** a secret value of `environment` makes the file invalid, and Compose repeats it in its message
- **THEN** the message of wtctl does not hold the value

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
