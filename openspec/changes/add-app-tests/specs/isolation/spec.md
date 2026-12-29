# isolation Specification Delta

## Purpose

What two worktrees of one project can do at the same time with a real app, given only the project config and its hooks.

## ADDED Requirements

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
