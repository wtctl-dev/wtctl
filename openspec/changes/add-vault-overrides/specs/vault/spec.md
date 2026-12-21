# Spec Delta

## ADDED Requirements

### Requirement: A value for one environment
`wtctl vault set <name> --environment` SHALL store the value for the environment
of the current worktree, whichever folder of the worktree it is run in. It SHALL
NOT change the value of the project, nor that of another environment.

#### Scenario: Two worktrees
- **WHEN** `STRIPE_KEY` is stored for the project, two worktrees are attached, and
  `wtctl vault set STRIPE_KEY --environment` stores another value in the first
- **THEN** `wtctl env` prints the new value in the first
- **AND** it prints the value of the project in the second

#### Scenario: The project has none
- **WHEN** nothing is stored for the project, and a value is stored with
  `--environment`
- **THEN** `wtctl env` prints it in that worktree
- **AND** the value is missing in every other one

### Requirement: The end of a value for one environment
A value of an environment SHALL be removed when the environment is. It SHALL stay
when the worktree is moved or changes branch, and when the value of the project is
overwritten or removed.

#### Scenario: Detached and attached again
- **WHEN** a worktree with a value of its own is detached and attached again
- **THEN** `wtctl env` prints the value of the project
- **AND** the database holds nothing of the old value

#### Scenario: Cleanup
- **WHEN** an environment with a value of its own is removed with `wtctl cleanup`
- **THEN** the database holds nothing of that value

#### Scenario: The project gets another key
- **WHEN** an environment has a value of its own, and `wtctl vault set STRIPE_KEY`
  is run in its worktree
- **THEN** `wtctl env` there prints the same value as before

### Requirement: Going back to the value of the project
`wtctl vault remove <name> --environment` SHALL remove the value of the
environment only. Without the flag, `remove` SHALL remove that of the project
only.

#### Scenario: Back to the shared key
- **WHEN** an environment has a value of its own, and
  `wtctl vault remove STRIPE_KEY --environment` is run in its worktree
- **THEN** `wtctl env` there prints the value of the project

### Requirement: What the flag needs
With `--environment`, `set` and `remove` SHALL need an attached worktree. When it
is not attached, they SHALL fail with the error code `not_attached`, and in a copy
with `worktree_copied`. `set` with the flag and without a name SHALL fail with the
error code `usage`.

#### Scenario: Not attached
- **WHEN** `wtctl vault set STRIPE_KEY --environment` is run in a worktree that is
  not attached
- **THEN** the command fails with the error code `not_attached`
- **AND** nothing is stored, for the project either

#### Scenario: No name
- **WHEN** `wtctl vault set --environment` is run
- **THEN** the command fails with the error code `usage`

### Requirement: Where a value in the list comes from
`wtctl vault list` SHALL report the value that applies in the current worktree, and
SHALL say when it is one of the environment. In JSON, each object SHALL also hold
`source`, which is `project`, `environment`, or `null` when the value is missing.

#### Scenario: One value is overridden
- **WHEN** `MAIL_TOKEN` and `STRIPE_KEY` are stored for the project, the
  environment has its own `STRIPE_KEY`, and `wtctl vault list --json` is run there
- **THEN** `source` is `project` for the first and `environment` for the second

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl vault list` is run in a worktree that is not attached
- **THEN** the command succeeds and lists the values of the project

### Requirement: The scope in the output
In JSON, `data` of `vault set` and `vault remove` SHALL also hold `environment`,
the ID of the environment when `--environment` was given, and `null` otherwise. The
human form SHALL say whether the value is that of the project or of the
environment.

#### Scenario: A value of the environment
- **WHEN** `wtctl vault set STRIPE_KEY --environment --json` stores a value in a
  worktree with the environment `k7m2x9qd`
- **THEN** `data.environment` is `k7m2x9qd`
