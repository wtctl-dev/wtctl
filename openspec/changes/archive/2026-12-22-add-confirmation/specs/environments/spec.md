# Spec Delta

## MODIFIED Requirements

### Requirement: The detach command
`wtctl detach` SHALL remove the environment of the current worktree and then
its `.wtctl` folder. It SHALL change nothing else in the worktree, and SHALL
NOT affect another environment. It SHALL ask first, and SHALL list the
resources of the environment and the values of the vault that are stored for
it. When the worktree has another environment by the time of the answer, it
SHALL change nothing and fail with the error code `not_confirmed`.

#### Scenario: An attached worktree
- **WHEN** `wtctl detach` is run in an attached worktree
- **THEN** the worktree has no `.wtctl` folder and is not attached
- **AND** every other file in the worktree is unchanged
- **AND** the other worktrees of the project are attached as before

#### Scenario: What is listed
- **WHEN** the environment has the resource `dev` of `api` and its own value `STRIPE_KEY`, and
  `wtctl detach` asks
- **THEN** the question names the ID of the environment, `api.dev` and `STRIPE_KEY`

#### Scenario: Another environment during the question
- **WHEN** `wtctl detach` asks, another command detaches the worktree and attaches it again,
  and `y` is typed
- **THEN** the command fails with the error code `not_confirmed`, and the new environment stays

### Requirement: Detaching again
In a worktree that is not attached and is not a copy, `detach` SHALL succeed.
It SHALL remove a `.wtctl` folder that is left there, and SHALL NOT ask.

#### Scenario: Detach is run twice
- **WHEN** `wtctl detach` is run in a worktree that was detached
- **THEN** the command succeeds and says that the worktree was not attached

#### Scenario: A detach was killed half-way
- **WHEN** the server has removed an environment, the `.wtctl` folder is still
  there, and `wtctl detach` is run
- **THEN** the command succeeds and the folder is gone

### Requirement: The cleanup command
`wtctl cleanup <id>...` SHALL remove each environment it is given, with
everything `detach` would remove of it. It SHALL change no file in any
worktree. It SHALL ask once for all of them, and SHALL list for each what
`detach` would, and its last known path. It SHALL need a server, and without
one SHALL fail with the error code `server_not_running`. Without an ID, it
SHALL be a command line wtctl cannot accept.

#### Scenario: A worktree was deleted
- **WHEN** the folder of an attached worktree is deleted, and `wtctl cleanup`
  is run with its environment's ID in another worktree of the project
- **THEN** `wtctl status --all --json` there no longer lists the ID in
  `data.unmatched`
- **AND** the ports of that environment are free for other environments

#### Scenario: Several at once
- **WHEN** two attached worktrees are deleted and `wtctl cleanup` is run with
  both IDs
- **THEN** neither environment is left

#### Scenario: No ID
- **WHEN** `wtctl cleanup` is run without an ID
- **THEN** the command fails with the error code `usage`

#### Scenario: One question
- **WHEN** `wtctl cleanup` is run on a terminal with the IDs of two environments, and `y` is
  typed
- **THEN** both are removed, and nothing more is asked

#### Scenario: It would fail anyway
- **WHEN** `wtctl cleanup` is run with the ID of an environment that a worktree there still has
- **THEN** the command fails with the error code `environment_attached`, and nothing is asked

#### Scenario: A worktree comes back during the question
- **WHEN** `wtctl cleanup` asks, the folder of the worktree with that environment is moved back,
  and `y` is typed
- **THEN** the command fails with the error code `environment_attached`, and nothing is removed
