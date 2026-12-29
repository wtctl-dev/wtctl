# isolation Specification Delta

## ADDED Requirements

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
