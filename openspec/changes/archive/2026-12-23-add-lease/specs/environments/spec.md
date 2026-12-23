# Spec Delta

## ADDED Requirements

### Requirement: The pool in the folder
When `.wtctl` holds worktrees of the pool, `detach` SHALL leave them and everything in them as they are, and git SHALL go on
ignoring the folder. The same SHALL hold when `attach` fails and takes back what it did.

#### Scenario: Detach in the main checkout
- **WHEN** a worktree in `.wtctl/worktrees` has uncommitted changes, and `wtctl detach --yes` is run in the main checkout
- **THEN** the main checkout is not attached
- **AND** the worktree has its changes, and its environment is as before
- **AND** `git status` in the main checkout reports no changes

## MODIFIED Requirements

### Requirement: Nothing outside the worktree
The server SHALL NOT record the path of a repository, and SHALL record the
path of a worktree only as its last known path. wtctl SHALL NOT write into the
`.git` folder of a repository. Only git does, when wtctl runs it to create a
worktree or to change what is checked out in one of the pool.

#### Scenario: A worktree is attached
- **WHEN** `wtctl attach` has been run in a worktree
- **THEN** no file of wtctl is in the `.git` folder
- **AND** the only path in the database is the root of the worktree, as the
  last known path of its environment

#### Scenario: A worktree is leased
- **WHEN** `wtctl lease login-page` has been run
- **THEN** no file of wtctl is in the `.git` folder

### Requirement: The detach command
`wtctl detach` SHALL remove the environment of the current worktree and then
its `.wtctl` folder, apart from what belongs to the pool. It SHALL change no
other file, and SHALL NOT affect another environment. It SHALL ask first, and
SHALL list the resources of the environment and the values of the vault that
are stored for it. When the worktree has another environment by the time of the
answer, it SHALL change nothing and fail with the error code `not_confirmed`.

#### Scenario: An attached worktree
- **WHEN** `wtctl detach` is run in an attached worktree that has nothing of the pool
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
It SHALL remove a `.wtctl` folder that is left there, apart from what belongs to
the pool, and SHALL NOT ask.

#### Scenario: Detach is run twice
- **WHEN** `wtctl detach` is run in a worktree that was detached
- **THEN** the command succeeds and says that the worktree was not attached

#### Scenario: A detach was killed half-way
- **WHEN** the server has removed an environment, the `.wtctl` folder is still
  there, and `wtctl detach` is run
- **THEN** the command succeeds and the folder is gone
