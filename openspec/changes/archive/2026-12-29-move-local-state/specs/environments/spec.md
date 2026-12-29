# Spec Delta

## MODIFIED Requirements

### Requirement: The folder in the worktree
`attach` SHALL keep the environment ID in the file
`.wtctl/local/environment.json` at the root of the worktree. Git SHALL ignore
`.wtctl/local` and nothing else in `.wtctl`, without a change to any file of the
project. A worktree in which this file is missing or cannot be understood SHALL
count as not attached.

#### Scenario: Git ignores the folder
- **WHEN** a worktree without changes is attached
- **THEN** `git status` reports no changes

#### Scenario: The folder was deleted
- **WHEN** the `.wtctl` folder of an attached worktree is deleted and
  `wtctl attach` is run
- **THEN** the worktree gets a new environment

#### Scenario: A file of the project
- **WHEN** a worktree is attached, and the file `.wtctl/hooks/README.md` is created
- **THEN** `git status` reports that file, and nothing else

### Requirement: The detach command
`wtctl detach` SHALL remove the environment of the current worktree and then
the folder `.wtctl/local`, apart from what belongs to the pool. It SHALL change no
other file, and SHALL NOT affect another environment. It SHALL ask first, and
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

### Requirement: Detaching again
In a worktree that is not attached and is not a copy, `detach` SHALL succeed.
It SHALL remove a folder `.wtctl/local` that is left there, apart from what belongs to
the pool, and SHALL NOT ask.

#### Scenario: Detach is run twice
- **WHEN** `wtctl detach` is run in a worktree that was detached
- **THEN** the command succeeds and says that the worktree was not attached

#### Scenario: A detach was killed half-way
- **WHEN** the server has removed an environment, the folder `.wtctl/local` is still
  there, and `wtctl detach` is run
- **THEN** the command succeeds and the folder is gone

### Requirement: Files that cannot be used
When `.wtctl/local` or its files cannot be read, written or removed, a
command SHALL fail with the error code `environment_file_failed`, and the
message SHALL name the path. `wtctl status --all` is the one exception: it
SHALL succeed, and SHALL report such a worktree with the state `unreadable`.

#### Scenario: The worktree is read-only
- **WHEN** `wtctl attach` is run in a worktree whose root cannot be written to
- **THEN** the command fails with the error code `environment_file_failed`
- **AND** the server has no new environment

### Requirement: Links in the worktree
wtctl SHALL NOT write through a symbolic link in the worktree. When `.wtctl`,
`.wtctl/local` or `.wtctl/local/environment.json` is a symbolic link, it SHALL count as a file that
cannot be used.

#### Scenario: A repository holds a link to a file of the user
- **WHEN** a repository holds `.wtctl/local/.gitignore` as a symbolic link to a file
  outside the worktree, and `wtctl attach` is run in a clone of it
- **THEN** that file is unchanged

#### Scenario: The folder is a link
- **WHEN** `.wtctl` is a symbolic link and `wtctl attach` is run
- **THEN** the command fails with the error code `environment_file_failed`

#### Scenario: The folder in it is a link
- **WHEN** a repository holds `.wtctl/local` as a symbolic link to a folder outside the worktree, and
  `wtctl attach` is run in a clone of it
- **THEN** the command fails with the error code `environment_file_failed`, and nothing is written in
  that folder

### Requirement: The pool in the folder
When `.wtctl/local` holds worktrees of the pool, `detach` SHALL leave them and everything in them as they are, and git SHALL go on
ignoring the folder. The same SHALL hold when `attach` fails and takes back what it did.

#### Scenario: Detach in the main checkout
- **WHEN** a worktree in `.wtctl/local/worktrees` has uncommitted changes, and `wtctl detach --yes` is run in the main checkout
- **THEN** the main checkout is not attached
- **AND** the worktree has its changes, and its environment is as before
- **AND** `git status` in the main checkout reports no changes

## ADDED Requirements

### Requirement: Files of the project in the folder
Whatever is in `.wtctl` outside of `.wtctl/local` SHALL belong to the project. wtctl SHALL NOT change or remove
it. `detach` SHALL remove `.wtctl` only when nothing is left in it, and so SHALL an `attach` that fails and takes
back what it did.

#### Scenario: The project has files in the folder
- **WHEN** an attached worktree has the committed file `.wtctl/hooks/README.md`, and `wtctl detach`
  is run
- **THEN** the worktree has the file and no folder `.wtctl/local`
- **AND** `git status` reports no changes

#### Scenario: Attach takes back what it did
- **WHEN** a worktree that is not attached has the committed file `.wtctl/hooks/README.md`, and `wtctl attach`
  fails because the check of a resource fails
- **THEN** the worktree has the file, and no folder `.wtctl/local`
