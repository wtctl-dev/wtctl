# environments Specification

## Purpose

The environment of a worktree: how a worktree gets one, how it is recognised
after the folder was moved or copied, how it is reported on, and how it is
removed. What an environment holds belongs to the capability of each kind of
resource.

## Requirements

### Requirement: The attach command
`wtctl attach` SHALL give the current worktree an environment of its project.
It SHALL do so for any git worktree, whichever tool created it and whether or
not another worktree of the project is attached. It SHALL NOT move or
recreate the worktree.

#### Scenario: The first worktree of a project
- **WHEN** `wtctl attach` is run in a worktree that git created, and no
  worktree of the project is attached
- **THEN** the command succeeds and the worktree is attached

#### Scenario: A bare repository
- **WHEN** `wtctl attach` is run in a worktree of a bare repository
- **THEN** the command succeeds and the worktree is attached

### Requirement: Attaching again
In a worktree that is attached, `attach` SHALL keep the environment, with and
without `--override`, and SHALL report it. It SHALL change nothing, except that
it makes generated values that are missing or whose generator was changed, and
that `--config` and `--default-config` change which config the worktree uses.

#### Scenario: Attach is run twice
- **WHEN** `wtctl attach` is run in a worktree that is attached
- **THEN** the command succeeds and reports the same environment as before

#### Scenario: Override in an attached worktree
- **WHEN** `wtctl attach --override` is run in a worktree that is attached
  and is not a copy
- **THEN** the worktree keeps its environment

#### Scenario: Attach without the flag keeps the choice
- **WHEN** a worktree was attached with `--config wtctl.yaml` and
  `wtctl attach` is run in it
- **THEN** the worktree goes on using that file

#### Scenario: The config asks for a new port
- **WHEN** a worktree is attached, a port is added to the config in force, and
  `wtctl attach` is run in the worktree
- **THEN** `wtctl status` shows the new port

#### Scenario: The config cannot be used
- **WHEN** a worktree is attached, the config in force breaks a rule, and
  `wtctl attach` is run in the worktree
- **THEN** the command fails with the error code `config_invalid`
- **AND** the worktree is attached to the same environment as before

### Requirement: The environment ID
The server SHALL issue each environment an ID that no other environment it
knows has. An ID SHALL be eight lower-case letters and digits, the first of
which is a letter. It SHALL NOT change for as long as the environment exists.

#### Scenario: Two worktrees
- **WHEN** two worktrees are attached
- **THEN** their environments have different IDs

#### Scenario: The worktree changes branch
- **WHEN** an attached worktree is switched to another branch
- **THEN** `wtctl status` reports the same environment

### Requirement: The folder in the worktree
`attach` SHALL keep the environment ID in the file
`.wtctl/environment.json` at the root of the worktree. Git SHALL ignore the
folder, without a change to any file of the project. A worktree in which this
file is missing or cannot be understood SHALL count as not attached.

#### Scenario: Git ignores the folder
- **WHEN** a worktree without changes is attached
- **THEN** `git status` reports no changes

#### Scenario: The folder was deleted
- **WHEN** the `.wtctl` folder of an attached worktree is deleted and
  `wtctl attach` is run
- **THEN** the worktree gets a new environment

### Requirement: Nothing outside the worktree
The server SHALL NOT record the path of a worktree or of a repository. wtctl
SHALL NOT write into the `.git` folder of a repository.

#### Scenario: A worktree is attached
- **WHEN** `wtctl attach` has been run in a worktree
- **THEN** the path of the worktree is not in the database
- **AND** no file of wtctl is in the `.git` folder

### Requirement: A worktree that was moved
An attached worktree SHALL stay attached to the same environment when its
folder, or a folder above it, is renamed or moved on the same filesystem.

#### Scenario: The folder is renamed
- **WHEN** the folder of an attached worktree is renamed
- **THEN** `wtctl status`, run in the renamed folder, reports the same
  environment

### Requirement: A worktree that was copied
A folder that was copied together with its `.wtctl` folder SHALL NOT count as
attached. There, `attach` SHALL fail with the error code `worktree_copied`,
and the message SHALL name `wtctl attach --override`. With `--override`,
`attach` SHALL give the copy a new environment. Neither SHALL change the
environment of the original.

#### Scenario: Attach in a copy
- **WHEN** an attached worktree is copied and `wtctl attach` is run in the
  copy
- **THEN** the command fails with the error code `worktree_copied`

#### Scenario: Override in a copied repository
- **WHEN** a repository whose main checkout is attached is copied and
  `wtctl attach --override` is run in the copy
- **THEN** the copy is attached to a new environment
- **AND** the original is attached to the environment it had

#### Scenario: Override in a copy of a linked worktree
- **WHEN** the folder of an attached linked worktree is copied and
  `wtctl attach --override` is run in the copy
- **THEN** the copy is attached to a new environment
- **AND** the original is attached to the environment it had

### Requirement: An environment the server does not know
When the server does not know the environment a worktree names, the worktree
SHALL NOT count as attached, and `attach` SHALL give it a new environment.

#### Scenario: The database was lost
- **WHEN** a worktree is attached, the server's database is deleted, the
  server is started again and `wtctl attach` is run
- **THEN** the worktree is attached to a new environment

### Requirement: The detach command
`wtctl detach` SHALL remove the environment of the current worktree and then
its `.wtctl` folder. It SHALL change nothing else in the worktree, and SHALL
NOT affect another environment. It SHALL NOT ask for confirmation.

#### Scenario: An attached worktree
- **WHEN** `wtctl detach` is run in an attached worktree
- **THEN** the worktree has no `.wtctl` folder and is not attached
- **AND** every other file in the worktree is unchanged
- **AND** the other worktrees of the project are attached as before

### Requirement: Detaching again
In a worktree that is not attached and is not a copy, `detach` SHALL succeed.
It SHALL remove a `.wtctl` folder that is left there.

#### Scenario: Detach is run twice
- **WHEN** `wtctl detach` is run in a worktree that was detached
- **THEN** the command succeeds and says that the worktree was not attached

#### Scenario: A detach was killed half-way
- **WHEN** the server has removed an environment, the `.wtctl` folder is still
  there, and `wtctl detach` is run
- **THEN** the command succeeds and the folder is gone

### Requirement: Detaching a copy
In a copy, `detach` SHALL fail with the error code `worktree_copied` and
change nothing.

#### Scenario: Detach in a copy
- **WHEN** an attached worktree is copied and `wtctl detach` is run in the
  copy
- **THEN** the command fails with the error code `worktree_copied`
- **AND** the original is attached to the environment it had

### Requirement: The output of attach and detach
In JSON, `data` of both commands SHALL hold the path of the worktree as the
string `worktree`, and `environment`. For `attach` that is the environment's
ID, the boolean `created` SHALL say whether the environment is new, and
`config` SHALL be the file chosen with `--config`, or `null`. For `detach`,
`environment` is the ID of the one that was removed, or `null` when the
worktree was not attached.

#### Scenario: A new environment
- **WHEN** `wtctl attach --json` gives a worktree an environment
- **THEN** `data.environment` is its ID and `data.created` is `true`

#### Scenario: The environment was there
- **WHEN** `wtctl attach --json` is run in an attached worktree
- **THEN** `data.created` is `false`

#### Scenario: Nothing was attached
- **WHEN** `wtctl detach --json` is run in a worktree that is not attached
- **THEN** `data.environment` is `null`

### Requirement: The status command
`wtctl status` SHALL report on the current worktree: its path, its branch, its
environment and its state. It SHALL succeed whatever the state is. In any
state but attached, the human form SHALL name the command to run next.

#### Scenario: An attached worktree
- **WHEN** `wtctl status` is run in an attached worktree
- **THEN** it reports the worktree, its branch and its environment

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl status` is run in a worktree that is not attached
- **THEN** the command succeeds and says so
- **AND** it names `wtctl attach`

### Requirement: The output of status
In JSON, a worktree SHALL be an object with the strings `worktree`, `branch`,
`environment` and `state`, and the boolean `current`. `branch` is `null` when
none is checked out. `environment` is `null` unless the state is `attached`.
`data` of `wtctl status` SHALL be this object for the current worktree.
`state` SHALL be one of these:

- `attached`
- `not_attached`
- `copied`: the folder is a copy of an attached worktree
- `unknown`: the server does not know the environment the folder names

#### Scenario: An attached worktree
- **WHEN** `wtctl status --json` is run in an attached worktree
- **THEN** `data.state` is `attached` and `data.environment` is its ID

#### Scenario: A copy
- **WHEN** `wtctl status --json` is run in a copy of an attached worktree
- **THEN** `data.state` is `copied` and `data.environment` is `null`

### Requirement: Status of the whole project
`wtctl status --all` SHALL report on every worktree that git lists for the
repository and whose folder exists, and on the current one, as `worktrees`. A
folder that holds no `.git` is not a worktree, even if git lists it.
As `unmatched`, it SHALL list the IDs of the project's environments that none
of these worktrees has. It SHALL NOT report on any other project.

#### Scenario: Some worktrees are attached
- **WHEN** a project has an attached and an unattached worktree and
  `wtctl status --all --json` is run in one of them
- **THEN** `data.worktrees` holds both, each with its state
- **AND** `current` is `true` only for the one the command was run in

#### Scenario: An attached worktree was deleted
- **WHEN** the folder of an attached worktree is deleted and
  `wtctl status --all --json` is run in another worktree of the project
- **THEN** `data.unmatched` holds the ID of its environment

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

### Requirement: When a server is needed
`attach` SHALL need a server. `detach` and `status` SHALL need one when the
worktree names an environment, and `status --all` always. Without a server,
they SHALL fail with the error code `server_not_running`, and change nothing.

#### Scenario: Attach without a server
- **WHEN** `wtctl attach` is run and no server is running
- **THEN** the command fails with the error code `server_not_running`
- **AND** the worktree has no `.wtctl` folder

#### Scenario: Detach without a server
- **WHEN** `wtctl detach` is run in an attached worktree and no server is
  running
- **THEN** the command fails with the error code `server_not_running`
- **AND** the `.wtctl` folder is unchanged

### Requirement: Files that cannot be used
When the `.wtctl` folder or its files cannot be read, written or removed, a
command SHALL fail with the error code `environment_file_failed`, and the
message SHALL name the path. `wtctl status --all` is the one exception: it
SHALL succeed, and SHALL report such a worktree with the state `unreadable`.

#### Scenario: The worktree is read-only
- **WHEN** `wtctl attach` is run in a worktree whose root cannot be written to
- **THEN** the command fails with the error code `environment_file_failed`
- **AND** the server has no new environment

### Requirement: Links in the worktree
wtctl SHALL NOT write through a symbolic link in the worktree. When `.wtctl`
or `.wtctl/environment.json` is a symbolic link, it SHALL count as a file that
cannot be used.

#### Scenario: A repository holds a link to a file of the user
- **WHEN** a repository holds `.wtctl/.gitignore` as a symbolic link to a file
  outside the worktree, and `wtctl attach` is run in a clone of it
- **THEN** that file is unchanged

#### Scenario: The folder is a link
- **WHEN** `.wtctl` is a symbolic link and `wtctl attach` is run
- **THEN** the command fails with the error code `environment_file_failed`

### Requirement: Records that cannot be used
When the server cannot read or change its database to answer a request, the
command SHALL fail with the error code `database_failed`, and the message
SHALL name the server's log.

#### Scenario: The database is locked
- **WHEN** another program holds the database locked and `wtctl attach` is run
- **THEN** the command fails with the error code `database_failed`
- **AND** the worktree is not attached

### Requirement: Choosing a config
`wtctl attach --config <file>` SHALL record the file in the worktree, with or
without an environment already there. It SHALL record nothing when the config is
not valid, or when there is no such file, which is the error code
`config_not_found`. A file inside the worktree SHALL still be found after the
worktree was moved.

#### Scenario: An attached worktree
- **WHEN** `wtctl attach --config wtctl.yaml` is run in an attached worktree
- **THEN** the worktree keeps its environment and uses that file

#### Scenario: The file is not valid
- **WHEN** `wtctl attach --config wtctl.yaml` is run in an attached worktree
  and the file breaks a rule
- **THEN** the command fails with the error code `config_invalid`
- **AND** the worktree uses the config it used before

#### Scenario: The worktree is moved
- **WHEN** a worktree that was attached with `--config wtctl.yaml` is renamed
  and `wtctl env` is run in it
- **THEN** it uses the file in the renamed folder

### Requirement: Going back to the config in force
`wtctl attach --default-config` SHALL end the choice, and the worktree SHALL
use the config that is in force for the project. `--config` together with
`--default-config` SHALL be a command line wtctl cannot accept.

#### Scenario: Ending a trial
- **WHEN** a worktree was attached with `--config wtctl.yaml`,
  `wtctl attach --default-config` is run, and then `wtctl env`
- **THEN** it prints the value from the base branch
- **AND** the worktree has the environment it had

#### Scenario: Detaching
- **WHEN** a worktree was attached with `--config wtctl.yaml`, and is detached
  and attached again without a flag
- **THEN** it uses the config that is in force for the project

### Requirement: A chosen config in status
In JSON, each worktree that `wtctl status` reports SHALL also hold `config`,
the file chosen with `--config`, or `null`. In human form, `wtctl status` SHALL
name the file when there is one.

A worktree whose environment belongs to another project than the one of the
config SHALL NOT count as `unknown`.

#### Scenario: A worktree with a config of its own
- **WHEN** a worktree was attached with `--config wtctl.yaml` and
  `wtctl status` is run in it
- **THEN** the output names that file

#### Scenario: The chosen config is of another project
- **WHEN** an attached worktree is attached again with `--config` and a file with
  another project ID, and `wtctl status --all --json` is run in it
- **THEN** the `state` of the worktree is `attached`

#### Scenario: Any other worktree
- **WHEN** a worktree was attached without the flag and `wtctl status --json`
  is run in it
- **THEN** `data.config` is `null`

### Requirement: Ports in status
`wtctl status` without `--all` SHALL show the ports that the environment of the
worktree has, also those that the config no longer asks for. It SHALL NOT make
any. In JSON, `data` SHALL also hold `ports`, a list of objects with the strings
`namespace` and `name`, the name of the variable, and the number `port`, sorted
by the first two. It is empty when the worktree is not attached.

#### Scenario: An environment with a port
- **WHEN** the variable `PORT` of `web` has the port 21374 and
  `wtctl status --json` is run
- **THEN** `data.ports` is `[{"namespace":"web","name":"PORT","port":21374}]`

#### Scenario: The human form
- **WHEN** the same environment is reported without `--json`
- **THEN** the output names `web.PORT` and `21374`

#### Scenario: A branch without a config
- **WHEN** `wtctl status` is run in an attached worktree for which there is no
  config
- **THEN** the command succeeds and shows the ports

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl status --json` is run in a worktree that is not attached
- **THEN** `data.ports` is an empty list

### Requirement: Values left behind in status
`wtctl status` without `--all` SHALL name the generated values that the
environment has and the config in force does not ask for, and the command that
removes each. In JSON, `data` SHALL also hold `leftovers`, a list of objects
with the strings `namespace` and `name`. It SHALL be `null` when the config
cannot be used, and the command SHALL then succeed all the same.

#### Scenario: A variable was taken out
- **WHEN** an environment has a port for `web.OLD_PORT`, the config no longer has
  that variable, and `wtctl status` is run
- **THEN** the output names `wtctl rotate OLD_PORT --namespace web`

#### Scenario: Nothing is left behind
- **WHEN** the config asks for every value that the environment has, and
  `wtctl status --json` is run
- **THEN** `data.leftovers` is an empty list

#### Scenario: The config cannot be used
- **WHEN** the config in force breaks a rule and `wtctl status --json` is run in
  an attached worktree
- **THEN** the command succeeds and `data.leftovers` is `null`
