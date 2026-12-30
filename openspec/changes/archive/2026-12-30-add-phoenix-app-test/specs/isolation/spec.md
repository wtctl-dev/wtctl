# isolation Specification Delta

## ADDED Requirements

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
