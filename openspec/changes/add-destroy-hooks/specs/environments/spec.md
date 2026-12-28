# Spec Delta

## MODIFIED Requirements

### Requirement: The detach command
`wtctl detach` SHALL remove the environment of the current worktree and then
the folder `.wtctl/local`, apart from what belongs to the pool. Only the destroy hooks SHALL
change other files, and no other environment SHALL be affected. It SHALL ask first, and
SHALL list the resources of the environment and the values of the vault that
are stored for it. When the worktree has another environment by the time of the
answer, it SHALL change nothing and fail with the error code `not_confirmed`.

#### Scenario: An attached worktree
- **WHEN** `wtctl detach` is run in an attached worktree that has nothing of the pool, and no file
  of the project in `.wtctl`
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
