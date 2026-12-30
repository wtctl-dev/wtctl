# isolation Specification Delta

## ADDED Requirements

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
