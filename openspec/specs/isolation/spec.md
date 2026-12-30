# isolation Specification

## Purpose

What two worktrees of one project can do at the same time with a real app, given only the project config and its hooks.

## Requirements

### Requirement: Setting up at the same time
Two worktrees of one project SHALL be attached at the same time without one failing because of the other. After that, the app SHALL
run in each without another step, when its hooks install, migrate and seed.

#### Scenario: Two new worktrees
- **WHEN** a project has hooks that install its dependencies and migrate and seed its database, and `wtctl attach` is run in two new
  worktrees at the same time
- **THEN** both succeed, and the app starts in each with the seeded data

### Requirement: Running at the same time
The app SHALL be able to run in two worktrees at the same time, each on a port of its own. What one stores, the other SHALL NOT see.

#### Scenario: A record in one worktree
- **WHEN** the app runs in both worktrees, and a record is added through the app of the first
- **THEN** the app of the first shows the record, and that of the second does not

### Requirement: Testing at the same time
The test suites of an app SHALL be able to run in two worktrees at the same time, also when they empty their tables. They SHALL NOT
change the data of an app that runs meanwhile.

#### Scenario: Suites that overlap
- **WHEN** the test suites of two worktrees each empty a table and add a record of their own, both have done so, and only then does
  each look at the table
- **THEN** each finds its own record and no other
- **AND** the apps that run in the two worktrees still have their data

#### Scenario: A framework with a test database of its own
- **WHEN** the framework creates its test database under a name that it makes from that of the app, and deletes it after the run
- **THEN** both suites succeed, and only the databases that wtctl created are left

### Requirement: Removing one of two
Removing the environment of one worktree SHALL NOT disturb the app in another. When the last environment is removed, nothing of the
project SHALL be left on the server.

#### Scenario: One worktree is finished
- **WHEN** the app runs in the second worktree, and `wtctl detach --yes` is run in the first
- **THEN** the app of the second still shows its data
- **AND** after `wtctl detach --yes` in the second, the Postgres server has no database and no role of the project

### Requirement: Starting with the dependencies of the main checkout
When `copy` in the config selects the folders of an app's dependencies and of what was compiled from them, the app SHALL run in a new
worktree without downloading or compiling a dependency again.

#### Scenario: A compiled language
- **WHEN** the main checkout has compiled an app with its dependencies, `copy` selects both folders, and `wtctl attach` is run in a new
  worktree, with a hook that migrates the database with a task of the app
- **THEN** the hook succeeds, and no dependency is compiled

### Requirement: Tests with a database from wtctl
A test suite that uses the database it is given SHALL be able to run on a second database of its environment, which a variant of the
config names. The database of the app SHALL stay as it is.

#### Scenario: Tests in two worktrees
- **WHEN** the variant `test` has a database of its own, and `wtctl exec --variant test` runs the suites of two worktrees at the same
  time, each of which empties its tables
- **THEN** both suites succeed, and the apps in both worktrees still have their data

### Requirement: Services from a Compose file
An app whose services are in a Compose file SHALL be able to run and to be tested in two worktrees at the same time, without a change to
that file, also when it fixes a port of the machine.

#### Scenario: The same port in the file
- **WHEN** the Compose file publishes Postgres on port 5432 of the machine, the databases of the app and of its tests are on that
  server, and `wtctl attach` is run in two new worktrees at the same time
- **THEN** both succeed, and each worktree has a server of its own
- **AND** the app and its test suite run in both at the same time, and neither sees the data of the other

#### Scenario: Both worktrees are finished
- **WHEN** `wtctl detach --yes` has been run in both worktrees
- **THEN** no container, volume or network of the project is left

### Requirement: Settings in an env file
An app that reads its settings from an env file SHALL find those of its own worktree there. When it is started with
`wtctl exec --variant`, the values of the variant SHALL count more than those in the file.

#### Scenario: The tests of an app with an env file
- **WHEN** wtctl has written the address of the app's database to `.env`, the app reads that file, and
  `wtctl exec --variant test` runs its tests
- **THEN** the tests use the database of the variant, and the data of the app stays as it is

### Requirement: Several apps in one repository
The apps of one repository SHALL be able to run and to be tested at the same time, in two worktrees at once. Each app SHALL have a port
and databases of its own in each worktree, also when all of them use one server from a Compose file. The hooks of an app SHALL work on
the databases of that app.

#### Scenario: Two apps in two worktrees
- **WHEN** a repository has the namespaces `api` and `web`, whose databases are on the server of the root namespace, and
  `wtctl attach` is run in two new worktrees at the same time
- **THEN** both succeed, and all four apps run at the same time, each with the data that its own hooks have seeded
- **AND** a record that is added through one app is in none of the other three

#### Scenario: Four test suites at once
- **WHEN** the suites of both apps run in both worktrees, each started with `wtctl exec --namespace`, and overlap
- **THEN** all four succeed, and the apps still have their data

### Requirement: An app that calls another
An app whose variable refers to the port of another app SHALL reach the one in its own worktree.

#### Scenario: A website and its API
- **WHEN** `web` has `API_URL: http://localhost:${api.PORT}`, both apps run in two worktrees, and a record is added to the `api` of the
  first
- **THEN** `web` in the first worktree gets the record from `API_URL`, and `web` in the second does not
