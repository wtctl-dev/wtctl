# hooks Specification

## Purpose

The scripts of a project that wtctl runs at certain moments in the life of an environment: where they are, when and
how they run, what they get, and what happens when one fails.

## Requirements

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

### Requirement: The steps of a hook
A file in the folder of a hook whose name starts with two digits and a hyphen SHALL be a step. The steps SHALL run one at a
time, sorted by the bytes of their names. Any other file SHALL be ignored, and so SHALL a name that ends in `~`.

#### Scenario: The order
- **WHEN** `after-create` holds `20-seed.sh`, `10-migrate.sh` and `15-roles.py`
- **THEN** they run in the order `10-migrate.sh`, `15-roles.py`, `20-seed.sh`
- **AND** each starts after the one before it has ended

#### Scenario: A helper
- **WHEN** `after-create` also holds `lib.sh`, `README.md` and `10-migrate.sh~`
- **THEN** none of these runs

### Requirement: When the create hooks are due
The create hooks of a namespace SHALL be due in an environment until all of their steps have succeeded in one run of
`attach`. They SHALL be due again when `attach` creates a resource of the namespace, also from scratch. The server SHALL keep
this. `attach` SHALL run the hooks that are due, and no others.

#### Scenario: Attach is run twice
- **WHEN** `wtctl attach` has succeeded with a step, and is run again without a change
- **THEN** the step does not run again

#### Scenario: A database is rebuilt
- **WHEN** a setting of the resource `dev` of `api` is changed, and `wtctl attach` is run
- **THEN** the create hooks of `api` run, and those of the other namespaces do not

#### Scenario: A new password
- **WHEN** `wtctl rotate` has given a resource a new password, and `wtctl attach` is run
- **THEN** no step runs

#### Scenario: Every lease
- **WHEN** a leased worktree is given back with `wtctl detach --yes`, and `wtctl lease` hands it out again
- **THEN** the create hooks run again

### Requirement: Hooks that come later
A namespace whose create hooks had no step so far SHALL count as one whose hooks are due. When they have succeeded, a step
that is added SHALL NOT make them due.

#### Scenario: The first hook of a project
- **WHEN** a worktree was attached before the project had hooks, its branch gets `after-create/10-seed.sh`, and `wtctl
  attach` is run
- **THEN** the step runs

#### Scenario: A further step
- **WHEN** the create hooks have succeeded, `after-create/20-more.sh` is added, and `wtctl attach` is run
- **THEN** no step runs

### Requirement: The moment of the create hooks
`before-create` SHALL run after `attach` has checked the resources and copied files, and before it creates, renews or removes
a resource. `after-create` SHALL run when every resource is ready and every env file is written. The steps of one hook
SHALL run for every namespace before `attach` goes on.

#### Scenario: A file that a container needs
- **WHEN** a step of `before-create` writes a file, and creating a resource needs it
- **THEN** `wtctl attach` succeeds in a new worktree

#### Scenario: The database is there
- **WHEN** a step of `after-create` runs `psql "$DATABASE_URL"`, and `DATABASE_URL` holds the address of a new database
- **THEN** the step can connect

#### Scenario: A check fails
- **WHEN** a resource needs a program that is missing, and `wtctl attach` is run
- **THEN** the command fails, and no step has run

### Requirement: The order of the namespaces
The steps of the root namespace SHALL run first, and then those of the others, sorted by name.

#### Scenario: Dependencies at the root
- **WHEN** `root`, `api` and `web` each have a step in `after-create`
- **THEN** they run in this order

### Requirement: How a step runs
A step SHALL run in the folder of its namespace, with the variables that `wtctl exec` gives a program for this namespace. A
variable without a value SHALL not be set. A step SHALL have no input. What it prints, on either stream, SHALL go to the
standard error of `attach`.

#### Scenario: The same by hand
- **WHEN** a step of `api` in `apps/api` prints its folder and its variables, and `wtctl exec --namespace api
  .wtctl/hooks/after-create/10-show.sh` is run in `apps/api`
- **THEN** both runs print the same, apart from `WTCTL_HOOK` and `WTCTL_NEW_RESOURCES`

#### Scenario: JSON
- **WHEN** a step prints `hello`, and `wtctl attach --json` is run
- **THEN** standard output holds one JSON document without `hello`, and standard error holds `hello`

#### Scenario: A step asks something
- **WHEN** a step reads from standard input
- **THEN** it gets the end of the input at once

### Requirement: Outputs before the resources are created
At `before-create`, a variable that needs an output of a resource which is not recorded yet SHALL not be set. When a
resource is about to be created from scratch, the variable SHALL still have the value of the old one.

#### Scenario: A new environment
- **WHEN** `DATABASE_URL` holds `${resource.dev.URL}`, and `wtctl attach` is run in a new worktree
- **THEN** a step of `before-create` does not have `DATABASE_URL`, and one of `after-create` has it

#### Scenario: Saving what is there
- **WHEN** a setting of `dev` is changed, and a step of `before-create` writes a dump of `"$DATABASE_URL"`
- **THEN** the dump holds the data of the old database

### Requirement: What only a step gets
A step SHALL have the variable `WTCTL_HOOK`, the name of its hook. A step of `after-create` SHALL also have
`WTCTL_NEW_RESOURCES`: the names of the resources of its namespace that were created since the create hooks last succeeded,
sorted and with a space between two. It SHALL be empty when there are none.

#### Scenario: One of two databases is new
- **WHEN** `api` has `dev`, the hooks have succeeded, `test` is added to the config, and `wtctl attach` is run
- **THEN** a step of `after-create` has `WTCTL_NEW_RESOURCES` with the value `test`

#### Scenario: After a failure
- **WHEN** `attach` creates `dev`, a step of `after-create` fails, and `wtctl attach` is run again
- **THEN** the step has `WTCTL_NEW_RESOURCES` with the value `dev` in both runs

### Requirement: A step that fails
When a step cannot be started, ends with another exit status than 0 or is ended by a signal, no further step SHALL run, and
`attach` SHALL fail with the error code `hook_failed`. The message SHALL name the step and how it ended. It SHALL say that the
next `wtctl attach` starts again from the first step.

#### Scenario: The second of three
- **WHEN** `20-seed.sh` ends with the exit status 3, between `10-migrate.sh` and `30-more.sh`
- **THEN** `wtctl attach` fails with the error code `hook_failed`, and `30-more.sh` has not run
- **AND** the message names `20-seed.sh`, `3` and `wtctl attach`

#### Scenario: Before the resources
- **WHEN** a step of `before-create` fails
- **THEN** no resource was created, renewed or removed

### Requirement: Going on after a step has failed
When a create hook has failed, the worktree SHALL be attached, and what was created SHALL stay. The next `attach` SHALL start
the create hooks of that namespace again from the first step of `before-create`. The same SHALL hold when `attach` was
interrupted.

#### Scenario: The cause is gone
- **WHEN** `20-seed.sh` has failed, is corrected, and `wtctl attach` is run
- **THEN** `10-migrate.sh` and `20-seed.sh` run, and the command succeeds
- **AND** the environment and its database are the same as before

#### Scenario: The change is taken back
- **WHEN** a setting of a resource is changed, a step of `before-create` fails, the setting is changed back, and `wtctl attach`
  is run
- **THEN** all steps of the namespace run

#### Scenario: Attach is killed
- **WHEN** `wtctl attach` is killed while a step runs, and is run again
- **THEN** all steps run

#### Scenario: One of two apps
- **WHEN** the hooks of `api` have succeeded, a step of `web` fails, and `wtctl attach` is run again
- **THEN** only the steps of `web` run

#### Scenario: A lease
- **WHEN** a step fails in `wtctl lease login-page`
- **THEN** the worktree is leased, and the message names it and `wtctl attach`

### Requirement: Mistakes in the folder of the hooks
These SHALL be mistakes: a `.wtctl` in the folder of a namespace that is a symbolic link, a `.wtctl/hooks` or a hook in it that
is not a folder, a step that is not an executable file, a name in the folder of a hook that starts with
a digit but not with two digits and a hyphen, and such a name or a step in a folder that is no hook, or beside the
folders. `attach` SHALL fail with the error code `hook_invalid` before it changes anything. The message SHALL list all of them.

#### Scenario: Not executable
- **WHEN** `after-create/10-migrate.sh` is not executable, and `wtctl attach` is run in a new worktree
- **THEN** the command fails with the error code `hook_invalid`, and the message names `chmod +x` and the file
- **AND** the worktree is not attached

#### Scenario: A misspelt hook
- **WHEN** `.wtctl/hooks/after-created` holds `10-migrate.sh`
- **THEN** `wtctl attach` fails, and the message names `after-created` and the hooks that there are

#### Scenario: One digit
- **WHEN** `after-create` holds `5-migrate.sh`
- **THEN** `wtctl attach` fails, and the message says that the name needs two digits

#### Scenario: A hook that is a file
- **WHEN** `.wtctl/hooks/after-create` is a file or a symbolic link that leads nowhere
- **THEN** `wtctl attach` fails, and the message names it and says that it has to be a folder

#### Scenario: A linked folder
- **WHEN** `.wtctl` in the folder of an app is a symbolic link to a folder with hooks
- **THEN** `wtctl attach` and `wtctl validate` fail with the error code `hook_invalid`, and no step runs

#### Scenario: Another folder
- **WHEN** `.wtctl/hooks/lib` holds only `common.sh`
- **THEN** that is no mistake

### Requirement: Attaching without hooks
With `--no-hooks`, `attach` and `lease` SHALL run no step, and SHALL NOT look for mistakes in the hooks. Hooks that are
due SHALL stay so.

#### Scenario: One run without
- **WHEN** `wtctl attach --no-hooks` is run in a new worktree, and then `wtctl attach`
- **THEN** no step runs in the first, and all of them run in the second

### Requirement: Commands inside a step
When `WTCTL_HOOK` is set and not empty, `attach`, `lease` and `detach` SHALL change nothing and fail with the error code
`inside_hook`. The message SHALL name the variable.

#### Scenario: Attach in a step
- **WHEN** a step of `after-create` runs `wtctl attach`
- **THEN** that command fails with the error code `inside_hook`, and no step is started again

#### Scenario: Exec in a step
- **WHEN** a step of the root namespace runs `wtctl exec --variant test npm run migrate`
- **THEN** the program runs with the variables of the variant

### Requirement: Hooks in the output of attach
Before a step starts, a line on standard error SHALL name it. In JSON, `data` of `attach` SHALL also hold `hooks`, a list of the
steps that have run, in this order. Each SHALL be an object with the strings `namespace`, `hook` and `step`, the path of the
file from the root of the worktree.

#### Scenario: One step
- **WHEN** `wtctl attach --json` runs `10-migrate.sh` of `api` in `apps/api`
- **THEN** `data.hooks` is `[{"namespace":"api","hook":"after-create","step":"apps/api/.wtctl/hooks/after-create/10-migrate.sh"}]`

#### Scenario: Nothing was due
- **WHEN** `wtctl attach --json` runs no step
- **THEN** `data.hooks` is an empty list

### Requirement: Hooks in status
`wtctl status` without `--all` SHALL name each namespace whose create hooks are due and have a step, and SHALL name `wtctl
attach`. In JSON, `data` SHALL also hold `hooks_due`, the sorted list of their names. It SHALL be `null` when the config or the
folder of the hooks cannot be used, and the command SHALL then succeed all the same.

#### Scenario: A step has failed
- **WHEN** a step of `api` has failed, and `wtctl status --json` is run
- **THEN** `data.hooks_due` is `["api"]`

#### Scenario: No hooks
- **WHEN** the project has no hooks, and `wtctl status --json` is run
- **THEN** `data.hooks_due` is an empty list

#### Scenario: Not attached
- **WHEN** a worktree with hooks is not attached, and `wtctl status --json` is run in it
- **THEN** `data.hooks_due` is an empty list

### Requirement: Hooks in validate
When the config is valid, `wtctl validate` SHALL look for mistakes in the hooks of its namespaces, and SHALL also report a step
that git ignores. When there are any, it SHALL fail with the error code `hook_invalid`, with `problems` in the form of those of a
config. `line` and `key` are `null`. Otherwise `data` SHALL also hold `hooks`, the list of all steps in the form that `attach`
has. The human form SHALL name them.

#### Scenario: A list of the steps
- **WHEN** `root` has `after-create/10-migrate.sh`, and `wtctl validate` is run
- **THEN** the command succeeds, and the output names the step

#### Scenario: Two mistakes
- **WHEN** one step is not executable, another has one digit, and `wtctl validate --json` is run
- **THEN** `error.problems` holds an object for each, whose `file` is the path of the step

#### Scenario: Git ignores the hooks
- **WHEN** `.gitignore` holds `.wtctl/`, a step is not tracked, and `wtctl validate` is run
- **THEN** the command fails, and the message says that git ignores the step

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
variables of the namespace from wtctl. Before the first step of a namespace in `before-destroy`, `detach` SHALL warn on standard
error about each variable that has no value, as `exec` does.

#### Scenario: A value is missing
- **WHEN** the vault has no value for `BUCKET: ${vault.BUCKET}`, and `wtctl detach --yes` runs a step of `before-destroy`
- **THEN** a warning on standard error names `BUCKET` before the step starts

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
`hook_invalid` when there are any. The message SHALL list them and name `--no-hooks`. A `.wtctl` that is a symbolic link and a
`.wtctl/hooks` that is no folder SHALL count, because they hide the destroy hooks too. A mistake in another folder SHALL NOT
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
When the config in force cannot be used, and git finds a step or a mistake in a `before-destroy` or `after-destroy` folder of a
`.wtctl/hooks` in the worktree, `detach` SHALL remove nothing and fail as `env` does. The message SHALL also name `--no-hooks`.
Without one, `detach` SHALL NOT need the config. A file that is no step, such as the `README.md` that `init` creates, SHALL NOT
count.

#### Scenario: Hooks and a broken config
- **WHEN** the config in force breaks a rule, an app has `before-destroy/10-bucket.sh`, and `wtctl detach --yes` is run
- **THEN** the command fails with the error code `config_invalid`, and the message names `--no-hooks`

#### Scenario: No hooks and no config
- **WHEN** the project has no hooks, the base branch no longer has a config, and `wtctl detach --yes` is run
- **THEN** the command succeeds

#### Scenario: Only the folders of the hooks
- **WHEN** the project has only the folders that `wtctl init` has created, the config in force breaks a rule, and `wtctl
  detach --yes` is run
- **THEN** the command succeeds

### Requirement: Other commands while a destroy hook runs
From the answer until it has ended, `detach` SHALL keep other commands out of the worktree: another `detach` and `attach` SHALL
change nothing there and fail with the error code `detach_running`. When `detach` is killed at `after-destroy`, the same SHALL
hold until the step has ended.

#### Scenario: Detach is run twice
- **WHEN** a step of `after-destroy` runs in a leased worktree, and `wtctl detach --yes` is run there in another terminal
- **THEN** that command fails with the error code `detach_running`, and `wtctl lease` does not hand the worktree out yet

#### Scenario: Attach during a step
- **WHEN** a step of `after-destroy` runs, and `wtctl attach` is run in another terminal
- **THEN** that command fails with the error code `detach_running`

#### Scenario: Detach is killed
- **WHEN** `wtctl detach` alone is killed while a step of `after-destroy` runs, and is run again before the step has ended
- **THEN** the command fails with the error code `detach_running`

### Requirement: Another environment after a destroy hook
When a step deletes `.wtctl/local`, as `git clean -dfx` does, and the worktree has another environment afterwards, `detach` SHALL
leave that one alone. After `before-destroy`, it SHALL remove nothing and fail with the error code `not_confirmed`. After
`after-destroy`, it SHALL succeed and warn.

#### Scenario: Attached after the files were deleted
- **WHEN** a step of `after-destroy` deletes `.wtctl/local`, and `wtctl attach` is run in another terminal before the step ends
- **THEN** `wtctl detach` succeeds with a warning, and the worktree has the new environment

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
