# suspending Specification Delta

## Purpose

Stopping what an environment runs while nobody needs it, and starting it again with its data: which commands do so, and
what they say about it.

## ADDED Requirements

### Requirement: The suspend command
`wtctl suspend` SHALL stop every resource of the current worktree's environment that can stop. The data, the ports, the
generated values and the records of the resources SHALL stay. It SHALL NOT ask, SHALL run no hook, SHALL NOT need a config,
and SHALL NOT count as a use of the environment. In a worktree that is not attached, it SHALL fail with the error code
`not_attached`. The server SHALL never suspend an environment on its own.

#### Scenario: A database in a container
- **WHEN** an environment has a database in a container, and `wtctl suspend` is run
- **THEN** the container has stopped, and its volume is there

#### Scenario: Run again
- **WHEN** `wtctl suspend` is run in a suspended environment
- **THEN** it succeeds, and the environment is suspended since the first time

#### Scenario: Not attached
- **WHEN** `wtctl suspend` is run in a worktree without an environment
- **THEN** the command fails with the error code `not_attached`

### Requirement: Suspending another worktree
`wtctl suspend <branch>` SHALL do the same for the worktree of the repository that has the branch checked out. When there is
none, it SHALL stop nothing and fail with the error code `branch_not_found`. The current worktree SHALL stay as it is, unless
it has the branch, and SHALL NOT need an environment.

#### Scenario: By its branch
- **WHEN** two worktrees with containers are attached, and `wtctl suspend search` is run in the main checkout, where `search`
  is the branch of one of them
- **THEN** the containers of that one have stopped, and those of the other run

#### Scenario: No such worktree
- **WHEN** no worktree has the branch `search` checked out, and `wtctl suspend search` is run
- **THEN** the command fails with the error code `branch_not_found`

### Requirement: Suspending all others
`wtctl suspend --others` SHALL suspend the environment of every worktree that `wtctl status --all` reports, apart from the
current one. It SHALL pass over worktrees that are not attached, and SHALL succeed when there is nothing to suspend. When it
fails for one, also because `wtctl detach` works there, it SHALL go on with the others, and SHALL then fail and name each
worktree that failed with the reason. It SHALL NOT accept a branch.

#### Scenario: Three worktrees
- **WHEN** the main checkout and two linked worktrees are attached and have containers, and `wtctl suspend --others` is run in
  a linked one
- **THEN** the containers of the other two have stopped, and those of the current one run

#### Scenario: One fails
- **WHEN** the containers of one worktree cannot be stopped, and `wtctl suspend --others` is run in another one
- **THEN** the containers of all the others have stopped
- **AND** the command fails with the error code `resource_failed`, and names the worktree

### Requirement: Suspend and hooks
In a step of a hook, `wtctl suspend` SHALL stop nothing and fail with the error code `inside_hook`. In a worktree in which
`wtctl detach` works, it SHALL stop nothing and fail with the error code `detach_running`.

#### Scenario: In a step
- **WHEN** a step of `after-create` runs `wtctl suspend`
- **THEN** that command fails with the error code `inside_hook`, and the containers still run

#### Scenario: During detach
- **WHEN** `wtctl suspend` is run while a step of `before-destroy` runs
- **THEN** it fails with the error code `detach_running`, and the containers still run

### Requirement: Nothing to stop
An environment without a resource that can stop SHALL NOT become suspended. `wtctl suspend` SHALL succeed there, and SHALL
say that there is nothing to stop.

#### Scenario: A database on a server of the developer
- **WHEN** the only resource of an environment has the kind `postgres`, and `wtctl suspend` is run
- **THEN** the command succeeds, and the environment is not suspended

### Requirement: A resource that cannot be stopped
When a resource cannot be stopped, `wtctl suspend` SHALL stop the others, and SHALL then fail with the error code
`resource_failed` and name each one that failed with the reason. The suspension SHALL count as unfinished until a later
`wtctl suspend` has stopped everything.

#### Scenario: One of two
- **WHEN** an environment has two resources, the first cannot be stopped, and `wtctl suspend` is run
- **THEN** the command fails and names the first
- **AND** the second has stopped, and the suspension is unfinished

### Requirement: Commands that resume
In an environment whose suspension has begun, finished or not, `wtctl attach`, `exec`, `shell` and `rotate` SHALL start its
resources before they do anything that can need them. So SHALL `detach` before the first step of `before-destroy`. The
environment SHALL NOT count as suspended after that. `exec` and `shell` SHALL say on standard error that they start it.

#### Scenario: A test after a break
- **WHEN** an environment is suspended, and `wtctl exec` runs a program that reads the database
- **THEN** the program finds the data that was there before, at the same port

#### Scenario: A step that needs the database
- **WHEN** an environment is suspended, a step of `before-destroy` reads the database, and `wtctl detach --yes` is run
- **THEN** the step succeeds, and the environment is removed

#### Scenario: Detach without steps
- **WHEN** an environment is suspended, there is no step of `before-destroy`, and `wtctl detach --yes` is run
- **THEN** the environment is removed without having been resumed

#### Scenario: Another database on a server that has stopped
- **WHEN** an environment with a database on a server in a container is suspended, another database on that server is added
  to the config, taken out of it or changed, and `wtctl attach` is run
- **THEN** it succeeds, and the server has the databases that the config asks for

#### Scenario: Suspend was killed
- **WHEN** `wtctl suspend` is killed when one of two resources has stopped, and `wtctl exec` is run
- **THEN** both run before the program starts

### Requirement: What resuming changes
`exec` and `shell` SHALL start only resources that are ready, with the settings that are recorded. They SHALL NOT create,
rebuild or remove a resource because of a change in the config. They SHALL warn about a resource that is unfinished, and name
`wtctl attach`.

#### Scenario: A changed setting
- **WHEN** an environment is suspended, a setting of its database is changed in the config, and `wtctl exec` is run
- **THEN** the database runs with its data and its old setting

#### Scenario: An unfinished resource
- **WHEN** an environment with an unfinished resource is suspended, and `wtctl exec` is run
- **THEN** the program runs, and a warning names the resource and `wtctl attach`

### Requirement: An environment that cannot be resumed
When a resource cannot be started, `attach`, `exec`, `shell` and `rotate` SHALL fail with the error code `resource_failed` and
name it with the reason. The program SHALL NOT run, and `rotate` SHALL replace no value. `detach` SHALL fail in the same way,
remove nothing, and name `--no-hooks`. The environment SHALL stay suspended, and the next command SHALL try again.

#### Scenario: Docker does not run
- **WHEN** an environment is suspended, Docker does not run, and `wtctl exec npm test` is run
- **THEN** the command fails with the error code `resource_failed`, and the tests do not run
- **AND** it succeeds when it is run again after Docker was started

### Requirement: Resuming that is cut short
A suspension SHALL count as unfinished from the moment at which a command begins to resume the environment, and SHALL keep the
time at which it began. So a finished one SHALL mean that wtctl has left nothing running that can stop.

#### Scenario: One of two cannot be started
- **WHEN** an environment with two resources is suspended, and `wtctl attach` or `wtctl exec` starts the first and cannot start
  the second
- **THEN** the command fails and names the second
- **AND** `wtctl status` says that the environment is suspended, and that the suspension is unfinished

### Requirement: Commands that do not resume
No other command SHALL start a resource of a suspended environment. `wtctl env` SHALL print the variables as before, and SHALL
warn that the environment is suspended and name `wtctl attach`.

#### Scenario: Env
- **WHEN** an environment is suspended, and `wtctl env --json` is run
- **THEN** `data.variables` is the same as before, and `data.warnings` has one entry more, with the name `environment`
- **AND** no container was started

### Requirement: Starting and stopping at the same time
wtctl SHALL NOT start, stop or remove the resources of one environment at the same time. A command that would SHALL wait for
the other one, also when that was killed and a program that it has started goes on, and SHALL say so on standard error. A
program that `exec` or `shell` runs SHALL keep no command waiting. When several commands resume an environment at once, each
SHALL go on only when every resource runs. Commands in different environments SHALL NOT wait for each other.

#### Scenario: Exec during suspend
- **WHEN** `wtctl exec` is run while `wtctl suspend` is stopping a container
- **THEN** it waits, starts the container again, and then runs the program

#### Scenario: Several at once
- **WHEN** an environment is suspended, and `wtctl exec` is run in it five times at once
- **THEN** all five programs find the database

#### Scenario: Detach during exec
- **WHEN** an environment is suspended, and `wtctl detach --yes` is run while `wtctl exec` starts its containers
- **THEN** `detach` waits, and no container of the environment is left behind

#### Scenario: Suspend during a long program
- **WHEN** `wtctl exec` has resumed an environment and runs a dev server, and `wtctl suspend` is run
- **THEN** it stops the containers without waiting for the dev server

### Requirement: Attach and rotate at the same time
`attach` SHALL NOT give a resource a value that `rotate` replaces at the same time.

#### Scenario: Attach during rotate
- **WHEN** an environment is suspended, and `wtctl attach` is run while `wtctl rotate` starts its containers
- **THEN** the containers have the new values once both have ended

### Requirement: The suspension in the output
In JSON, each worktree that `wtctl status` reports, each environment in `unmatched` and each one of `wtctl server environments`
SHALL also hold `suspended`. It is `null`, or an object with `since`, a time in RFC 3339 in UTC, and the boolean `finished`. The
human forms SHALL show the same. That of `wtctl status` SHALL name the commands that resume, and for an unfinished suspension
`wtctl suspend`.

#### Scenario: A suspended environment
- **WHEN** `wtctl suspend` has succeeded, and `wtctl status --json` is run
- **THEN** `data.suspended.finished` is `true`, and `data.suspended.since` is the time of the suspension

#### Scenario: After resuming
- **WHEN** `wtctl attach` has succeeded in a suspended environment, and `wtctl status --json` is run
- **THEN** `data.suspended` is `null`

### Requirement: The output of suspend
In JSON, `data` of `wtctl suspend` SHALL hold `environments`, a list with one object for each environment, also without
`--others`. Each SHALL hold the strings `worktree` and `environment`, `suspended` as in `wtctl status`, and `resources`, a list of the
resources that can stop, each with the strings `namespace`, `name` and `kind`, sorted by the first two. The human form SHALL say that the data and the ports stay, and SHALL name the commands that resume.

#### Scenario: One container
- **WHEN** the environment has the resources `api.services` of the kind `compose` and `api.dev` of the kind `postgres`, and
  `wtctl suspend --json` is run
- **THEN** `data.environments` holds one object, whose `resources` holds `api.services` alone
- **AND** its `suspended.finished` is `true`
