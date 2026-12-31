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
it makes generated values that are missing or whose generator was changed, brings
the resources in line with the config, copies what is selected and the worktree
does not have, writes env files, and runs the create hooks that are due, and that
`--config` and `--default-config` change which config is used.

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

#### Scenario: The config asks for a new resource
- **WHEN** a worktree is attached, a resource is added to the config in force, and
  `wtctl attach` is run in the worktree
- **THEN** the resource is ready, and every other one is as before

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
any. In JSON, `data` SHALL also hold `ports`, a list of objects with the string
`namespace`, `variant`, a string or `null` for a default value, the string
`name`, the name of the variable, and the number `port`, sorted by the first
three. It is empty when the worktree is not attached.

#### Scenario: An environment with a port
- **WHEN** the variable `PORT` of `web` has the port 21374 and
  `wtctl status --json` is run
- **THEN** `data.ports` is `[{"namespace":"web","variant":null,"name":"PORT","port":21374}]`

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

#### Scenario: The port of a variant
- **WHEN** the variant `test` of `web` has the port 21375 for `PORT`, and `wtctl status` is run
- **THEN** the output names `web.test.PORT` and `21375`

### Requirement: Values left behind in status
`wtctl status` without `--all` SHALL name the generated values that the
environment has and the config in force does not ask for, and the command that
removes each. In JSON, `data` SHALL also hold `leftovers`, a list of objects
with the strings `namespace` and `name`, and with `variant`, a string or `null`.
It SHALL be `null` when the config cannot be used, and the command SHALL then
succeed all the same.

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

#### Scenario: A variant no longer has its own port
- **WHEN** an environment has a port for `web.PORT` and one for `web.test.PORT`, the config asks only for the first,
  and `wtctl status` is run
- **THEN** the output names `web.test.PORT` and `wtctl rotate PORT --namespace web`
- **AND** it says that this command also replaces `web.PORT`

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

#### Scenario: Git 2.56 or newer
- **WHEN** the same is done, and git says `gitfile does not point to a valid
  repository` in place of `not a git repository`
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

### Requirement: Every environment of the server
`wtctl server environments` SHALL list every environment the server knows, of
every project, with its project ID, its last known path and its last use. It
SHALL work in any folder, and SHALL change nothing. It SHALL need a server,
and without one SHALL fail with the error code `server_not_running`.

#### Scenario: Two projects
- **WHEN** a worktree of each of two projects is attached, and
  `wtctl server environments` is run in a folder that is in no repository
- **THEN** the output holds both environments, each with its project ID and
  the path of its worktree as the last known path

#### Scenario: A clone was deleted
- **WHEN** the clone of an attached worktree is deleted and
  `wtctl server environments` is run
- **THEN** the output holds the ID of its environment

#### Scenario: Nothing is attached
- **WHEN** `wtctl server environments` is run and the server knows no
  environment
- **THEN** the command succeeds and says so

### Requirement: The output of the list
In JSON, `data` SHALL hold `environments`, a list of objects with the strings
`project`, `environment`, `last_known_path` and `last_used`, the last two as in
`wtctl status --all`. The list SHALL be sorted by project, then by last known
path, with those without one last, then by environment. The human form SHALL
show the same, with how long ago each environment was used, and SHALL name
`wtctl cleanup`.

#### Scenario: One environment
- **WHEN** `wtctl server environments --json` is run and the server knows one
  environment
- **THEN** `data.environments` holds one object with `project`,
  `environment`, `last_known_path` and `last_used`

#### Scenario: The human form
- **WHEN** `wtctl server environments` is run and the server knows one
  environment
- **THEN** the output names `wtctl cleanup`

### Requirement: Missing vault values in attach
`attach` SHALL warn about each value of the vault that any namespace of the
config refers to and that is missing or cannot be decrypted, and SHALL name the
command that stores it. It SHALL succeed all the same, unless a resource needs
the value, and SHALL NOT ask for one. It SHALL do so also in a worktree that is
attached, where a value of the environment SHALL count.

#### Scenario: A new clone
- **WHEN** the config refers to `STRIPE_KEY`, nothing is stored, and
  `wtctl attach` is run
- **THEN** the worktree is attached
- **AND** a line on standard error names `wtctl vault set STRIPE_KEY`

#### Scenario: Nothing is missing
- **WHEN** the vault has every value that the config refers to, or the config
  refers to none, and `wtctl attach` is run
- **THEN** nothing is printed on standard error

#### Scenario: Only the environment has it
- **WHEN** the project has no `STRIPE_KEY`, the environment has one, and
  `wtctl attach` is run again in its worktree
- **THEN** nothing is printed on standard error

### Requirement: Warnings in the JSON of attach
In JSON, `data` of `wtctl attach` SHALL also hold `warnings`, a list of objects
with the strings `name` and `message`, sorted by name. `name` is the value of
the vault that is missing, the resource of which something was left behind, the
path that could not be copied, `copy` when it is about all copies, the variable
with its namespace that is not in an env file, or the path of an env file that
git does not ignore. It is empty when there is nothing to warn about.

#### Scenario: A value of the vault is missing
- **WHEN** the config refers to `STRIPE_KEY` in two namespaces, nothing is stored,
  and `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`

#### Scenario: Something cannot be copied
- **WHEN** `apps/web/dist` cannot be copied, and `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `apps/web/dist`

#### Scenario: An env file that git does not ignore
- **WHEN** `web` in `apps/web` has `env_files: [.env]`, git does not ignore the file, and
  `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `apps/web/.env`

### Requirement: Attach sets up the resources
`attach` SHALL set up every resource of the config in force, of every namespace. When it
succeeds, each of them SHALL be ready.

#### Scenario: A new worktree
- **WHEN** the config declares the resource `dev` in `api` and `web`, and `wtctl attach` is
  run in a worktree that is not attached
- **THEN** both resources are ready when the command ends

#### Scenario: Attach with another config
- **WHEN** a worktree is attached, and `wtctl attach --config` names a file without the
  resource `dev`
- **THEN** `dev` is removed, and the output says so

### Requirement: Attach that fails at a resource
When `attach` fails after it has recorded a resource, when an env file cannot be written, or when a
create hook fails, the worktree SHALL be attached, and the next `attach` SHALL go on in the same
environment. When it fails before, a worktree that was
not attached SHALL stay so, and the server SHALL have no new environment.

#### Scenario: A resource cannot be created
- **WHEN** `wtctl attach` is run in a worktree that is not attached, and the only resource
  cannot be created
- **THEN** the command fails with the error code `resource_failed`
- **AND** `wtctl status` says that the worktree is attached and the resource unfinished

#### Scenario: The check fails
- **WHEN** the same is run, and the program that the resource needs is missing
- **THEN** the worktree is not attached

#### Scenario: An env file cannot be written
- **WHEN** the config has no resource, an env file cannot be written, and `wtctl attach` is run in a
  worktree that is not attached
- **THEN** the command fails with the error code `environment_file_failed`
- **AND** the worktree is attached, and the next `wtctl attach` keeps its environment

#### Scenario: A step of before-create fails
- **WHEN** a step of `before-create` fails in a worktree that was not attached
- **THEN** the worktree is attached, and `wtctl exec` runs a program in it

### Requirement: A value that a resource needs
When a setting of a resource refers to a value that the shell or the vault does not have, or
that cannot be decrypted, `attach` SHALL fail with the error code `value_missing` before it
creates or removes a resource. The message SHALL list all such values, and for each of the
vault the command that stores it.

#### Scenario: Two values are missing
- **WHEN** one resource refers to `${vault.PG_ADMIN}` and another to `${shell.DB_HOST}`, and
  neither value is there
- **THEN** `wtctl attach` fails with the error code `value_missing`
- **AND** the message names `DB_HOST` and `wtctl vault set PG_ADMIN`

#### Scenario: Through a variable
- **WHEN** a setting holds `${ADMIN}`, that variable holds `${vault.PG_ADMIN}`, and nothing is
  stored
- **THEN** `wtctl attach` fails with the error code `value_missing`

### Requirement: Resources in the output of attach
In JSON, `data` of `wtctl attach` SHALL also hold `resources`, a list of
objects with the strings `namespace`, `name`, `kind` and `action`, sorted by
the first two. `action` is `kept`, `created`, `finished`, `renewed`, `rebuilt`
or `removed`. The human form SHALL name every one that was not kept.

#### Scenario: One is new and one is gone
- **WHEN** `test` was added to the config and `dev` taken out, both of `api`, and
  `wtctl attach --json` is run
- **THEN** the `action` of `dev` is `removed`, and that of `test` is `created`

#### Scenario: A rebuilt database
- **WHEN** a setting of `dev` was changed and `wtctl attach` is run
- **THEN** the output names `api.dev` and says that it is new, without what it held before

#### Scenario: A generator was changed
- **WHEN** the resource `dev` uses a generated value, its generator is changed in the config,
  and `wtctl attach --json` is run
- **THEN** the `action` of `dev` is `renewed`

### Requirement: Resources in status
`wtctl status` without `--all` SHALL show the resources that the environment has. In JSON,
`data` SHALL also hold `resources`, a list of objects with the strings `namespace`, `name`,
`kind` and `state`, sorted by the first two. `state` is `ready` or `unfinished`. The command
SHALL NOT contact a resource, and SHALL NOT show a secret.

#### Scenario: An unfinished resource
- **WHEN** `attach` failed while it created `api.dev`, and `wtctl status` is run
- **THEN** the output names `api.dev`, says that it is unfinished, and names `wtctl attach`

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl status --json` is run in a worktree that is not attached
- **THEN** `data.resources` is an empty list

### Requirement: The pool in the folder
When `.wtctl/local` holds worktrees of the pool, `detach` SHALL leave them and everything in them as they are, and git SHALL go on
ignoring the folder. The same SHALL hold when `attach` fails and takes back what it did.

#### Scenario: Detach in the main checkout
- **WHEN** a worktree in `.wtctl/local/worktrees` has uncommitted changes, and `wtctl detach --yes` is run in the main checkout
- **THEN** the main checkout is not attached
- **AND** the worktree has its changes, and its environment is as before
- **AND** `git status` in the main checkout reports no changes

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

### Requirement: The last use of worktrees in status
In JSON, each worktree that `wtctl status --all` reports SHALL also hold `last_used`, as in `unmatched`. It SHALL be `null` for a
worktree that is not attached. The human form SHALL show how long ago the environment of each worktree was used.

#### Scenario: Another worktree
- **WHEN** a worktree was attached two hours ago, no command of wtctl was run there since, and `wtctl status --all` is run in
  another worktree of the project
- **THEN** the output says that its environment was used two hours ago
