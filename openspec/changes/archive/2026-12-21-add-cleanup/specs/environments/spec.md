# Spec Delta

## ADDED Requirements

### Requirement: The cleanup command
`wtctl cleanup <id>...` SHALL remove each environment it is given, with
everything `detach` would remove of it. It SHALL change no file in any
worktree, and SHALL NOT ask for confirmation. It SHALL need a server, and
without one SHALL fail with the error code `server_not_running`. Without an ID,
it SHALL be a command line wtctl cannot accept.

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

### Requirement: Cleanup in any folder
`cleanup` SHALL work in any folder: in a worktree of any project, and in a
folder that is not in a git worktree. It SHALL remove an environment of
another project than the one of the folder it is run in.

#### Scenario: Outside a repository
- **WHEN** the clone of an attached worktree is deleted, and `wtctl cleanup` is
  run with its environment's ID in a folder that is in no repository
- **THEN** the environment is removed

#### Scenario: A linked worktree whose repository is gone
- **WHEN** a linked worktree is attached, its repository is deleted, and
  `wtctl cleanup` is run with its environment's ID in the linked worktree
- **THEN** the environment is removed

### Requirement: Cleanup of an environment that is attached
When `cleanup` is run in a git worktree, and a worktree that
`wtctl status --all` reports there has one of the environments it is given, it
SHALL fail with the error code `environment_attached` and SHALL remove none of
them. The message SHALL name that worktree and `wtctl detach`.

#### Scenario: The current worktree
- **WHEN** `wtctl cleanup` is run with the ID of the environment of the
  worktree it is run in
- **THEN** the command fails with the error code `environment_attached`
- **AND** the worktree is attached to that environment as before

#### Scenario: Another worktree, together with one that was deleted
- **WHEN** one worktree of a project is attached, the folder of another is
  deleted, and `wtctl cleanup` is run with both IDs in a third
- **THEN** the command fails with the error code `environment_attached`
- **AND** `wtctl status --all --json` still lists the deleted worktree's ID in
  `data.unmatched`

### Requirement: Cleanup of an environment the server does not know
When the server does not know one or more of the environments it is given,
`cleanup` SHALL remove the others, and SHALL then fail with the error code
`environment_not_found`. The message SHALL name the IDs it did not find and
those it removed. In JSON, `error` SHALL also hold `removed` and `not_found`,
lists of IDs.

#### Scenario: A misspelt ID
- **WHEN** the folder of an attached worktree is deleted, and `wtctl cleanup`
  is run with its environment's ID and an ID the server does not know
- **THEN** the command fails with the error code `environment_not_found`
- **AND** the environment of the deleted worktree is removed

#### Scenario: Cleanup is run twice
- **WHEN** `wtctl cleanup --json` is run with an ID that was removed before
- **THEN** the command fails with the error code `environment_not_found`
- **AND** `error.not_found` holds that ID and `error.removed` is empty

### Requirement: The output of cleanup
In JSON, `data` of `cleanup` SHALL hold `removed`, the list of the IDs it
removed. The human form SHALL name each, with its last known path when the
server has one.

#### Scenario: One environment
- **WHEN** `wtctl cleanup --json` removes the environment `k3j9x2ab`
- **THEN** `data.removed` is `["k3j9x2ab"]`

### Requirement: The last known path
Each time `attach` succeeds, the server SHALL record the path of the root of
the worktree as the environment's last known path. Other commands SHALL NOT
change it. The server SHALL NOT use it to find a worktree, to tell whether one
exists, or to decide anything else. Wherever it is shown, it SHALL be called
the last known path.

#### Scenario: A worktree that was moved and attached again
- **WHEN** an attached worktree is renamed, `wtctl attach` is run in it, and
  its folder is deleted
- **THEN** `wtctl status --all` in another worktree shows the renamed path
  for its environment

### Requirement: The last use
The server SHALL record when an environment was last used by `attach`,
`status`, `env`, `exec`, `shell` or `rotate` run in its worktree, to the
minute. `status --all` SHALL NOT count as a use of the environments of other
worktrees.

#### Scenario: A worktree that is not used
- **WHEN** a worktree is attached, its folder is deleted, and
  `wtctl status --all --json` is run twice in another worktree of the project
- **THEN** both report the same `last_used` for its environment

### Requirement: Environments without a worktree in status
In JSON, each environment in `unmatched` SHALL be an object with the strings
`environment`, its ID, `last_known_path`, and `last_used`, a time in RFC 3339
in UTC. The last two SHALL be `null` when the server has none. The human form
SHALL show the same, with how long ago the environment was used.

#### Scenario: An environment the server knows the path of
- **WHEN** the folder of a worktree attached at `/home/me/app-login` is deleted
  and `wtctl status --all --json` is run in another worktree of the project
- **THEN** `data.unmatched` holds an object whose `last_known_path` is
  `/home/me/app-login`, and whose `last_used` is a time in RFC 3339

#### Scenario: The human form
- **WHEN** the same is run without `--json`
- **THEN** the output names the ID, the last known path and how long ago the
  environment was used

## MODIFIED Requirements

### Requirement: Nothing outside the worktree
The server SHALL NOT record the path of a repository, and SHALL record the
path of a worktree only as its last known path. wtctl SHALL NOT write into the
`.git` folder of a repository.

#### Scenario: A worktree is attached
- **WHEN** `wtctl attach` has been run in a worktree
- **THEN** no file of wtctl is in the `.git` folder
- **AND** the only path in the database is the root of the worktree, as the
  last known path of its environment

### Requirement: Status of the whole project
`wtctl status --all` SHALL report on every worktree that git lists for the
repository and whose folder exists, and on the current one, as `worktrees`. A
folder that holds no `.git` is not a worktree, even if git lists it.
As `unmatched`, it SHALL list the project's environments that none of these
worktrees has. It SHALL NOT report on any other project.

#### Scenario: Some worktrees are attached
- **WHEN** a project has an attached and an unattached worktree and
  `wtctl status --all --json` is run in one of them
- **THEN** `data.worktrees` holds both, each with its state
- **AND** `current` is `true` only for the one the command was run in

#### Scenario: An attached worktree was deleted
- **WHEN** the folder of an attached worktree is deleted and
  `wtctl status --all --json` is run in another worktree of the project
- **THEN** `data.unmatched` holds an object with the ID of its environment

#### Scenario: One worktree cannot be read
- **WHEN** the `.wtctl` folder of one worktree cannot be read and
  `wtctl status --all --json` is run in another worktree of the project
- **THEN** the command succeeds, and the state of that worktree is
  `unreadable`
- **AND** `data.worktrees` holds every other worktree with its state

#### Scenario: The repository is kept outside the worktree
- **WHEN** `wtctl status --all --json` is run in a submodule
- **THEN** `data.worktrees` holds the submodule, and not the folder of its
  repository

#### Scenario: Another project
- **WHEN** worktrees of two projects are attached and `wtctl status --all` is
  run in one project
- **THEN** nothing of the other project is in the output
