# postgres Specification

## Purpose

Databases on a Postgres server that already runs: which server is used, what each environment gets
there, what an app learns of it, and what is removed again.

## Requirements

### Requirement: A database for each environment
A resource of the kind `postgres` SHALL be an empty database of its own in each environment, with a
role of its own that owns it. `attach` SHALL create both. wtctl SHALL NOT start or stop a server.

#### Scenario: Two worktrees
- **WHEN** the config declares `dev: { kind: postgres }`, two worktrees are attached, and a table is
  created in the database of the first
- **THEN** the database of the second does not have the table

#### Scenario: Two databases in one environment
- **WHEN** the config declares `dev` and `test`, both of the kind `postgres`
- **THEN** the environment has two databases and two roles

### Requirement: Which server
Without the setting `server`, the server SHALL be the one that `psql` reaches in the shell in which
`attach` is run. `server` MAY hold `host`, `port`, `user` and `password`, each of which SHALL take the
place of what `psql` would use. `password` SHALL be a secret setting.

#### Scenario: The server of the shell
- **WHEN** `PGHOST` and `PGPORT` lead to a server, the config has no `server`, and `wtctl attach` is run
- **THEN** the database is on that server

#### Scenario: Only the port is given
- **WHEN** a resource holds `server: { port: 5433 }`
- **THEN** the database is on the server at port 5433, and the rest is as `psql` would have it

#### Scenario: Another setting
- **WHEN** `server` holds `prot: 5433`
- **THEN** the config is not valid, and the message names `prot`

### Requirement: The server is remembered
Until a database is removed, every command SHALL look for it on the server that it was created on,
whatever the shell or the config says since.

#### Scenario: Cleanup in another shell
- **WHEN** a worktree was attached with `PGPORT=5433`, its folder is deleted, and
  `wtctl cleanup --yes` is run with its environment's ID in a shell without `PGPORT`
- **THEN** the database on the server at port 5433 is gone

### Requirement: What the outputs hold
The outputs SHALL be `HOST`, `PORT`, `NAME`, `USER`, `PASSWORD` and `URL`, an address of the form
`postgresql://user:password@host:port/name`. When `psql` reaches the server through a Unix socket,
`HOST` SHALL be `localhost`. `PASSWORD` and `URL` SHALL be secret.

#### Scenario: An app connects
- **WHEN** `DATABASE_URL` holds `${resource.dev.URL}`, and `wtctl exec` runs
  `sh -c 'psql "$DATABASE_URL" -c "select 1"'`
- **THEN** the command succeeds

#### Scenario: A Unix socket
- **WHEN** `psql` reaches the server through a Unix socket at port 5432
- **THEN** `HOST` is `localhost` and `PORT` is `5432`

### Requirement: The app can connect
`attach` SHALL call a database ready only after it has connected to it with the address, the role and
the password of the outputs. When that fails, `attach` SHALL fail with the error code
`resource_failed`, and the message SHALL name the address and the reason.

#### Scenario: The server listens only on its socket
- **WHEN** the server does not accept connections over the network, and `wtctl attach` is run
- **THEN** the command fails with the error code `resource_failed`
- **AND** the message names `localhost` and the port

### Requirement: The rights of the role
The role SHALL be a superuser, so that a framework can create databases and install extensions with
it. The documentation SHALL say that an app can therefore change and delete every database on the
server.

#### Scenario: A framework makes its test database
- **WHEN** a program that runs through `wtctl exec` creates a database and an extension with the role
- **THEN** both succeed

### Requirement: What is checked first
`attach` SHALL fail with the error code `resource_failed` before it creates a resource when `psql` is
not installed, when the server cannot be reached, when its version is below 13, or when the user is not
a superuser there. The message SHALL name which it is, and the server.

#### Scenario: No psql
- **WHEN** there is no `psql` on the `PATH`, and `wtctl attach` is run in a worktree that is not attached
- **THEN** the command fails with the error code `resource_failed`, and the message names `psql`
- **AND** the worktree is not attached

#### Scenario: A user with few rights
- **WHEN** `server.user` is not a superuser
- **THEN** the command fails, and the message names the user and the server

#### Scenario: A password is needed
- **WHEN** the server wants a password and none is given
- **THEN** the command fails, and does not ask for one

### Requirement: Removing a database
Removing a resource SHALL delete its database and its role, also when a program is still connected. It
SHALL succeed when they are gone already.

#### Scenario: The app still runs
- **WHEN** a program holds a connection to the database, and `wtctl detach --yes` is run
- **THEN** the database and the role are gone

#### Scenario: Deleted by hand
- **WHEN** the database was deleted by hand, and `wtctl detach --yes` is run
- **THEN** the command succeeds without a warning

### Requirement: Databases that the application created
wtctl SHALL NOT delete a database that it did not create. When Postgres does not delete the role because
of one, the role SHALL stay, and the warning SHALL name the role and the databases that it owns.

#### Scenario: A test database is left
- **WHEN** a framework created `test_dev` with the role, and `wtctl detach --yes` is run
- **THEN** the command succeeds, and the database of the resource is gone
- **AND** `test_dev` and the role are there, and a warning names both

#### Scenario: The database is rebuilt
- **WHEN** a framework created `test_dev` with the role, a setting of the resource is changed so that
  the server stays the same, and `wtctl attach` is run
- **THEN** the command succeeds, and an app can connect to the new database

### Requirement: A server that cannot be reached on removal
When the server cannot be reached, `detach` and `cleanup` SHALL succeed, and the warning SHALL name the
database, the role and the server.

#### Scenario: The server was stopped
- **WHEN** the server is stopped, and `wtctl detach --yes` is run
- **THEN** the worktree is not attached
- **AND** a line on standard error names the database, its host and its port

### Requirement: A new password for the role
When the password of the role is replaced, the database SHALL keep its data, and the role SHALL accept
only the new password.

#### Scenario: Rotate
- **WHEN** a table was created in the database, and `wtctl rotate` is run
- **THEN** a program that is started with `wtctl exec` can read the table
- **AND** the old password is refused, if the server asks for passwords

### Requirement: Passwords are not shown
wtctl SHALL NOT pass a password as an argument of a program, and SHALL NOT print one in a message or a
warning. It SHALL ask the server not to write to its log the statements that hold one.

#### Scenario: A statement fails
- **WHEN** the server refuses the statement that sets a password
- **THEN** neither the message of wtctl nor the log of the server holds the password
