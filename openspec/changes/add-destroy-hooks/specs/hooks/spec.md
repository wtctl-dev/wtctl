# Spec Delta

## MODIFIED Requirements

### Requirement: Where hooks are
The hooks of a namespace SHALL be the folders `before-create`, `after-create`, `before-destroy` and `after-destroy` in
`.wtctl/hooks` in the folder of the namespace. The config in force SHALL say which namespaces there are. The hooks SHALL be
those in the worktree, whatever the base branch has. A namespace without such a folder SHALL have no hooks.

#### Scenario: Two apps
- **WHEN** `root` and `api` in `apps/api` each have a step in their own `.wtctl/hooks/after-create`, and `wtctl attach` is
  run in a new worktree
- **THEN** both steps run

#### Scenario: A hook on a branch
- **WHEN** only the branch of the worktree has `.wtctl/hooks/after-create/10-seed.sh`, and `wtctl attach` is run in it
- **THEN** the step runs

#### Scenario: An older branch
- **WHEN** the base branch has hooks, the branch of the worktree has none, and `wtctl attach` is run
- **THEN** the command succeeds and runs no step

## ADDED Requirements

### Requirement: The moment of the destroy hooks
In a worktree that is attached, `detach` SHALL run `before-destroy` when the question is answered or not needed, and before it
removes anything. It SHALL run `after-destroy` when the environment is gone, and before a worktree of the pool counts as free.
It SHALL run them also when the create hooks have never succeeded.

#### Scenario: The database is still there
- **WHEN** a step of `before-destroy` runs `psql "$DATABASE_URL"`, and `wtctl detach --yes` is run
- **THEN** the step can connect, and the database is gone afterwards

#### Scenario: The containers have stopped
- **WHEN** a service of a Compose file keeps its data in `./data`, and a step of `after-destroy` deletes that folder
- **THEN** the service no longer runs when the step starts

#### Scenario: The answer is no
- **WHEN** the question of `wtctl detach` is answered with `n`
- **THEN** no step runs

#### Scenario: Not attached
- **WHEN** `wtctl detach` is run in a worktree that is not attached
- **THEN** the command succeeds and runs no step

### Requirement: The order at the end
The steps of a destroy hook SHALL run one at a time, sorted by the bytes of their names. The namespaces SHALL come in the
reverse of the order that they have in a create hook, so the root namespace comes last.

#### Scenario: Three apps
- **WHEN** `root`, `api` and `web` each have a step in `before-destroy`
- **THEN** those of `web`, `api` and `root` run in this order

### Requirement: What a step gets at the end
A step of `before-destroy` SHALL run as one of a create hook does. One of `after-destroy` SHALL run in the same folder, with
the variables that `detach` was started with, `WTCTL_HOOK`, and those that `exec` sets about the worktree. It SHALL NOT get the
variables of the namespace from wtctl.

#### Scenario: After the environment
- **WHEN** the namespace declares `PORT: { generate: port }`, and `wtctl detach --yes` is run in a shell without `PORT`
- **THEN** a step of `before-destroy` has `PORT`, and one of `after-destroy` does not
- **AND** both have the same `WTCTL_ENVIRONMENT` and `WTCTL_WORKTREE`

### Requirement: A step of before-destroy that fails
When a step of `before-destroy` fails, no further step SHALL run, and `detach` SHALL remove nothing and fail with the error code
`hook_failed`. The message SHALL name the step, how it ended, and `--no-hooks`. The next `detach` SHALL start again from the
first step.

#### Scenario: A bucket cannot be deleted
- **WHEN** a step of `before-destroy` ends with the exit status 1, and `wtctl detach --yes` is run
- **THEN** the command fails with the error code `hook_failed`
- **AND** the worktree is attached, and its database has its data

### Requirement: A step of after-destroy that fails
When a step of `after-destroy` fails, no further step of that namespace SHALL run. `detach` SHALL go on with the others, SHALL
succeed, and SHALL warn and name the step and how it ended.

#### Scenario: One of two apps
- **WHEN** a step of `after-destroy` of `web` fails, `api` has one too, and `wtctl detach --yes --json` is run
- **THEN** the command succeeds, and the step of `api` has run
- **AND** `data.warnings` holds one object whose `name` is the path of the step of `web`

### Requirement: Mistakes in the destroy hooks
Before it asks, `detach` SHALL look for mistakes in the folders of the destroy hooks, and SHALL fail with the error code
`hook_invalid` when there are any. The message SHALL list them and name `--no-hooks`. A mistake in another folder SHALL NOT
matter to `detach`.

#### Scenario: Not executable
- **WHEN** `before-destroy/10-bucket.sh` is not executable, and `wtctl detach --yes` is run
- **THEN** the command fails with the error code `hook_invalid`, and the worktree is attached

#### Scenario: A mistake in a create hook
- **WHEN** `after-create/5-seed.sh` has one digit, and `wtctl detach --yes` is run
- **THEN** the command succeeds

### Requirement: Detaching without hooks
With `--no-hooks`, `detach` SHALL run no step, and SHALL need no config.

#### Scenario: A script that is broken
- **WHEN** a step of `before-destroy` always fails, and `wtctl detach --yes --no-hooks` is run
- **THEN** the command succeeds, and the environment is gone

### Requirement: Detaching without a config
When the config in force cannot be used, and git finds a file in a `before-destroy` or `after-destroy` folder of a
`.wtctl/hooks` in the worktree, `detach` SHALL remove nothing and fail as `env` does. The message SHALL also name `--no-hooks`.
Without such a file, `detach` SHALL NOT need the config.

#### Scenario: Hooks and a broken config
- **WHEN** the config in force breaks a rule, an app has `before-destroy/10-bucket.sh`, and `wtctl detach --yes` is run
- **THEN** the command fails with the error code `config_invalid`, and the message names `--no-hooks`

#### Scenario: No hooks and no config
- **WHEN** the project has no hooks, the base branch no longer has a config, and `wtctl detach --yes` is run
- **THEN** the command succeeds

### Requirement: Hooks and the pool
In a worktree of the pool, `detach` SHALL decide after the last step whether there is unfinished work.

#### Scenario: A step leaves a file
- **WHEN** a step of `before-destroy` writes a file that git does not ignore, and `wtctl detach --yes --json` is run in a
  leased worktree without other changes
- **THEN** `data.pool` is `unfinished`, and a warning names the file

#### Scenario: A step cleans up
- **WHEN** a step of `after-destroy` deletes `./data`, which git ignores, and the worktree is leased again
- **THEN** the new lease has no `./data`

### Requirement: Hooks in the output of detach
Before a step starts, a line on standard error SHALL name it. In JSON, `data` of `detach` SHALL also hold `hooks`, the steps
that have run, in the form and the order that they have in the output of `attach`.

#### Scenario: Two steps
- **WHEN** `root` has one step in each destroy hook, and `wtctl detach --yes --json` is run
- **THEN** `data.hooks` holds both, that of `before-destroy` first

### Requirement: Cleanup runs no hooks
`cleanup` SHALL run no step.

#### Scenario: A deleted worktree
- **WHEN** the folder of an attached worktree with destroy hooks is deleted, and `wtctl cleanup --yes` is run with the ID of its
  environment in another worktree that has the same hooks
- **THEN** the environment is removed, and no step has run
