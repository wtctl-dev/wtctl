# resources Specification

## Purpose

What an environment owns outside of wtctl, such as a database: how it is recorded,
created, rebuilt, removed and reported. What one kind of resource is and does
belongs to the capability of that kind.

## Requirements

### Requirement: Recorded before it is created
The server SHALL record a resource as unfinished before anything of it is created,
and SHALL call it ready only when a command reports that it is. The record SHALL
stay until the resource or its environment is removed.

#### Scenario: A command is killed half-way
- **WHEN** a resource is recorded, the command that creates it is killed, and the
  server is started again
- **THEN** the server has the record, and the resource is unfinished

#### Scenario: A resource is created
- **WHEN** a resource is recorded, and the command reports that it was created
- **THEN** the resource is ready, also after the server is started again

### Requirement: What tells resources apart
The namespace and the name together SHALL tell a resource from all others of its
environment. Recording one that is there SHALL take the place of its record.

#### Scenario: The same name in two namespaces
- **WHEN** `api` and `web` each have a resource `dev` in one environment
- **THEN** the server has two records

#### Scenario: Recorded again
- **WHEN** the resource `dev` of `api` is recorded with other settings
- **THEN** the server has one record of it, with the new settings

### Requirement: What a record holds
A record SHALL hold enough to find the resource and remove it without the config of
the project. It SHALL also hold the kind, a hash of the settings, and which other
resources and which generated values the resource uses.

#### Scenario: The worktree is gone
- **WHEN** a resource is recorded, and the folder of its worktree is deleted
- **THEN** the server gives everything that is needed to remove the resource

### Requirement: Values made for a resource
The server SHALL make the values that a resource asks for in the step that records
it, with the generators there are for variables. It SHALL do both or neither. A value
SHALL stay the same when the resource is recorded again, unless it cannot be
decrypted or its generator is another one.

#### Scenario: The request is sent again
- **WHEN** a resource that asks for a password is recorded twice
- **THEN** both answers hold the same password

#### Scenario: No port is free
- **WHEN** a resource asks for a port, and there is none to give
- **THEN** the resource is not recorded

#### Scenario: A port of a variable
- **WHEN** a variable and a resource each ask for a port
- **THEN** the two ports are different, in one environment and in two

### Requirement: The secrets of a resource
A secret of a resource SHALL be a secret value of the vault, whether the server made
it or a command supplied it. A record SHALL name it and SHALL NOT hold it.

#### Scenario: Somebody gets the database
- **WHEN** a resource has a password, and the file `wtctl.db` is searched for it
- **THEN** it is not found

#### Scenario: The key was lost
- **WHEN** a resource has a password, and the server is started without its key
- **THEN** the server gives the record, and says that the password cannot be
  decrypted

### Requirement: Nothing stays of a removed resource
When a command reports that a resource is removed, the server SHALL delete its record
together with its values, and its ports SHALL be free. It SHALL succeed too when there
is no such record.

#### Scenario: Reported twice
- **WHEN** a command reports twice that `api.dev` is removed
- **THEN** both succeed
- **AND** the database holds nothing of the resource

### Requirement: No resource is forgotten
The server SHALL remove an environment only when the request holds the record of every
resource that is recorded for it. A record of the same name that differs SHALL NOT do.
Otherwise the server SHALL change nothing, and SHALL say so.

#### Scenario: A resource that the caller does not know
- **WHEN** a command read the resources of an environment, another command records
  one more, and the first asks to remove the environment
- **THEN** the environment and all of its records are there as before

#### Scenario: One that was recorded anew
- **WHEN** a command read the resource `api.dev`, another command records `api.dev` on
  another server, and the first asks to remove the environment
- **THEN** the environment and all of its records are there as before

### Requirement: An environment that is gone
Recording a resource of an environment that the server does not know SHALL fail and
record nothing. A command that reports a resource as ready SHALL be told when there is
no record of it.

#### Scenario: The environment is removed meanwhile
- **WHEN** a resource is recorded, its environment is removed, and the command
  reports that the resource was created
- **THEN** the answer says that there is no such record

### Requirement: The order of resources
A resource SHALL be created after every resource that it uses, and removed before them.
Resources without a link between them SHALL be created in the order of their namespaces
and names.

#### Scenario: One uses another
- **WHEN** the resource `dev` uses an output of `pg`, and the environment is set up and
  then detached
- **THEN** `pg` is created before `dev`
- **AND** `dev` is removed before `pg`

#### Scenario: No links
- **WHEN** `web.dev`, `api.test` and `api.dev` use nothing of each other
- **THEN** they are created in the order `api.dev`, `api.test`, `web.dev`

### Requirement: Everything is checked first
Before `attach` creates or removes a resource, it SHALL check for each one that it is
going to create whether the program that it needs is there. When a check fails,
`attach` SHALL fail with the error code `resource_failed` and change no resource. The
message SHALL name the resource and what is missing.

#### Scenario: A program is missing
- **WHEN** the config has two new resources, and the program that the second needs is
  not installed
- **THEN** `attach` fails with the error code `resource_failed`
- **AND** neither resource is created
- **AND** the message names the second resource and the program

### Requirement: A resource that is as it should be
When a resource is ready and its settings are the same as when it was created, `attach` SHALL keep it and
its data, and SHALL make sure that it runs, unless it is inside of a resource that `attach` removes.

#### Scenario: Attach is run twice
- **WHEN** an environment has a ready resource, and `attach` is run again
- **THEN** nothing is created or removed, and its data is as before

#### Scenario: It has stopped
- **WHEN** a ready resource has stopped, and `attach` is run
- **THEN** it runs again with its data
- **AND** its `action` in the output is `kept`

### Requirement: Going on after an interruption
When a resource is unfinished and its settings are the same, `attach` SHALL finish it, unless it is inside of a resource
that `attach` removes. It SHALL succeed whichever part of the resource was there already. It SHALL finish what
was recorded, and SHALL NOT decide anew where the resource goes.

#### Scenario: Killed half-way
- **WHEN** `attach` is killed while it creates the second of three resources, and is run
  again
- **THEN** the first is left alone, and the second and the third are ready

#### Scenario: From another shell
- **WHEN** `attach` is killed while it creates a resource, and is run again from a shell
  in which the program would reach another server
- **THEN** the resource is finished on the server on which it was begun

#### Scenario: A password is corrected
- **WHEN** a resource cannot be created because the value of `${vault.PG_ADMIN}` is wrong,
  the right one is stored, and `attach` is run again
- **THEN** the resource is created with the right one

### Requirement: Changed settings
When the kind or the settings of a resource are not those that it was created with,
`attach` SHALL remove it and create it from scratch, without asking. It SHALL say which
resources it rebuilt, and why.

#### Scenario: A setting is changed
- **WHEN** a resource is ready, one of its settings is changed in the config, and
  `attach` is run
- **THEN** the old one is removed, a new one is ready, and the output names it

#### Scenario: It cannot be removed
- **WHEN** a setting is changed, and the old resource cannot be removed
- **THEN** `attach` fails with the error code `resource_failed`
- **AND** the record of the old resource is as before

### Requirement: What counts as a change
A setting SHALL count as changed when its text is another one after references are
filled in. For a secret, a generated value and an output of another resource, only the
reference SHALL count, and nothing of a secret that the config itself holds. Comments, spaces, quotes, the order of settings and the file that
they are in SHALL NOT count. The order of a list SHALL.

#### Scenario: Only the form is changed
- **WHEN** the settings of a resource are written in another order and with a comment,
  and `attach` is run
- **THEN** the resource is left alone

#### Scenario: A secret has another value
- **WHEN** a setting holds `${vault.PG_ADMIN}`, that value is stored anew, and `attach`
  is run
- **THEN** the resource is left alone
- **AND** the server has the new value for its removal

#### Scenario: A newer wtctl
- **WHEN** a wtctl that forms the hash in another way runs `attach`, and the config is as
  before
- **THEN** the resource is left alone

#### Scenario: A variable has another text
- **WHEN** a setting holds `${DB_HOST}`, the text of that variable is changed, and
  `attach` is run
- **THEN** the resource is rebuilt

### Requirement: A resource that is no longer in the config
`attach` SHALL remove a resource that the environment has and the config does not, with
its values, and SHALL say so.

#### Scenario: It is taken out
- **WHEN** a resource is taken out of the config and `attach` is run
- **THEN** it is removed, and the server has no record of it

### Requirement: A removed resource is forgotten at once
When `attach`, `detach` or `cleanup` has removed a resource, the server SHALL forget it
before the command goes on. The values that were made for it SHALL go with it, so a
resource that is rebuilt has new ones.

#### Scenario: The config is changed back
- **WHEN** a setting of `dev` is changed, `attach` removes `dev` and fails before it
  creates it, the setting is changed back, and `attach` is run again
- **THEN** `dev` is created

#### Scenario: Detach is cut short
- **WHEN** `detach` is killed after it removed one of two resources, and `attach` is run
- **THEN** that one is created again, and the other is left alone

### Requirement: A failure while creating
When a resource cannot be created, `attach` SHALL stop and fail with the error code
`resource_failed`. The message SHALL name the resource and the reason. What was
created SHALL stay, and the next `attach` SHALL go on from there.

#### Scenario: The second of three fails
- **WHEN** the second of three resources cannot be created
- **THEN** the first is ready, the second is unfinished, and the third is not recorded

### Requirement: Detach and cleanup remove resources
`detach` and `cleanup` SHALL remove every resource of an environment, and SHALL then
drop the environment. They SHALL NOT need the config of the project for it. Only the destroy
hooks, which `detach` runs, need it.

#### Scenario: Detach
- **WHEN** `wtctl detach` is run in a worktree whose environment has a resource
- **THEN** the resource is removed, and the database holds nothing of it

#### Scenario: The worktree is gone
- **WHEN** the folder of a worktree with a resource is deleted, and `wtctl cleanup` is
  run with the ID of its environment
- **THEN** the resource is removed

#### Scenario: One is created meanwhile
- **WHEN** another command records a resource while `detach` removes the others
- **THEN** `detach` removes that one too

### Requirement: A resource that cannot be removed
When `detach` or `cleanup` cannot remove a resource, it SHALL go on with the others, drop
the environment and succeed. It SHALL warn, and SHALL name the resource, where it is and
the reason, unless the resource goes with another one that it is inside of. The server
SHALL keep nothing of it. A kind that this wtctl does not know SHALL count as a resource
that cannot be removed.

#### Scenario: One of two
- **WHEN** an environment has two resources, the first cannot be removed, and
  `wtctl detach` is run
- **THEN** the command succeeds, and the second resource and the environment are gone
- **AND** a line on standard error names the first and the reason

### Requirement: What the application created
wtctl SHALL remove only what it created itself. When a part of a resource has to stay
because of something that the application created, the command SHALL go on, and SHALL
warn and name both. This SHALL hold for `attach` too.

#### Scenario: A part has to stay
- **WHEN** a resource is rebuilt, and a part of the old one has to stay
- **THEN** `attach` succeeds, and a warning names that part

### Requirement: A worktree that is detached meanwhile
When `attach` has created a resource or a part of it, and there is no record of it any more,
`attach` SHALL remove it again, and SHALL fail with the error code `not_attached`.

#### Scenario: Detach during attach
- **WHEN** the environment is removed while `attach` creates a resource
- **THEN** the resource does not stay behind

#### Scenario: Creating it fails too
- **WHEN** the environment is removed while `attach` creates a resource, and that fails
  half-way
- **THEN** no part of the resource stays behind

### Requirement: The name of what is created
What a resource is called outside of wtctl SHALL be made from the ID of the project, the
ID of the environment, the namespace and the name of the resource. It SHALL be at most 48
characters long, SHALL differ between any two resources, and SHALL stay when the
worktree changes branch.

#### Scenario: Two worktrees
- **WHEN** two worktrees of one project have the resource `api.dev`
- **THEN** the two have different names

#### Scenario: Long names
- **WHEN** a namespace and a resource each have a name of 32 characters
- **THEN** the name is 48 characters long, and holds both IDs in full

### Requirement: Warnings in the JSON of detach and cleanup
In JSON, `data` of `wtctl detach` and `wtctl cleanup` SHALL also hold `warnings`, a list of
objects with the strings `name` and `message`. `name` is the namespace and the name of the
resource with a dot between them, or `worktree` when it is about unfinished work in a worktree
of the pool. The list is empty when there is nothing to warn about.

#### Scenario: Something is left behind
- **WHEN** `wtctl detach --json` cannot remove the resource `dev` of `api`
- **THEN** `data.warnings` holds one object whose `name` is `api.dev`

#### Scenario: Nothing to warn about
- **WHEN** `wtctl detach --json` is run in a worktree without resources
- **THEN** `data.warnings` is an empty list

#### Scenario: Unfinished work
- **WHEN** a leased worktree has a changed file, and `wtctl detach --yes --json` is run in it
- **THEN** `data.warnings` holds one object whose `name` is `worktree`

### Requirement: Renewing a resource
When `rotate` or `attach` replaces a generated value that belongs to a resource or that a
resource uses, the resource SHALL get the new value, and SHALL keep its data. So SHALL every
resource that uses an output of it. No other resource SHALL be touched.

#### Scenario: A new password
- **WHEN** a resource has a password that wtctl made, and `wtctl rotate` is run
- **THEN** the new password works, the old one does not, and the data is as before

#### Scenario: A value of a variable
- **WHEN** the variable `KEY` has a generated text, a resource uses it, and
  `wtctl rotate KEY` is run
- **THEN** the resource has the new text

### Requirement: A renewal that is cut short
A resource SHALL be unfinished from the moment its value is replaced until it has the new
one. When a command ends in between, the next `attach` SHALL finish it, and the data SHALL be
kept.

#### Scenario: Killed half-way
- **WHEN** `wtctl rotate` is killed after the values were replaced, and `wtctl attach` is run
- **THEN** the resource is ready with the new value, and its data is as before

#### Scenario: It cannot be reached
- **WHEN** `wtctl rotate` is run and the resource cannot be reached
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`

### Requirement: What rotate needs for resources
`rotate` SHALL replace nothing and fail with the error code `value_missing` when renewing a
resource needs a value that is missing or cannot be decrypted, other than those that it
replaces. It SHALL replace nothing, fail with the error code `resource_failed` and name
`wtctl attach` when a resource that needs a new value uses an output of an unfinished one that
is not renewed with it, or when the config, which has other settings for it or no longer has
it, is needed to tell its new value.

#### Scenario: The admin password is missing
- **WHEN** a resource needs `${vault.PG_ADMIN}`, that value was removed, and `wtctl rotate` is
  run
- **THEN** the command fails with the error code `value_missing`
- **AND** every generated value is the same as before

#### Scenario: The settings were changed
- **WHEN** a resource uses `KEY`, another of its settings is changed in the config, and
  `wtctl rotate KEY` is run before `wtctl attach`
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`
- **AND** every generated value is the same as before

#### Scenario: What it uses is unfinished
- **WHEN** `web` uses an output of `dev`, creating `dev` again was cut short, and
  `wtctl rotate --all` is run
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`
- **AND** every generated value is the same as before

### Requirement: A resource that cannot be started
When a ready resource does not run and cannot be started, `attach` SHALL fail with the error code
`resource_failed`, and SHALL name the resource and the reason. The resource SHALL stay ready, and the next
`attach` SHALL try again.

#### Scenario: Starting fails once
- **WHEN** a ready resource has stopped, starting it fails, and `attach` is run again after the cause is gone
- **THEN** the first `attach` fails and names the resource
- **AND** the second succeeds, and the data is as before

#### Scenario: One that comes later
- **WHEN** the resource `dev` uses `pg`, and `pg` has stopped and cannot be started
- **THEN** `attach` fails, and does nothing with `dev`

### Requirement: Files of the worktree
A resource SHALL be created, started and renewed with the files that its namespace has in the worktree in
which the command is run. Removing it SHALL NOT need the worktree.

#### Scenario: The worktree was moved
- **WHEN** a worktree with a ready resource that uses a file of it is moved, and `attach` is run there
- **THEN** the resource uses the file in the new place

#### Scenario: The worktree is gone
- **WHEN** the folder of a worktree with such a resource is deleted, and `wtctl cleanup --yes` is run with the
  ID of its environment
- **THEN** the resource is removed

### Requirement: A resource whose namespace is gone
When `rotate` would have to renew a resource whose namespace the config no longer has, it SHALL replace nothing,
fail with the error code `resource_failed` and name `wtctl attach`.

#### Scenario: Rotate before attach
- **WHEN** the namespace of a resource is taken out of the config, and `wtctl rotate --all` is run before
  `wtctl attach`
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`
- **AND** every generated value is the same as before

### Requirement: A resource inside another one
A resource whose settings take its place from a resource that can stop is inside of that one, such as a database on a
server in a container. When it cannot be removed, and the other one is removed too, `detach`, `cleanup` and `attach` SHALL
go on without a warning about it, because it goes with the other one.

#### Scenario: A database on a server that has stopped
- **WHEN** an environment has a database on a server in a container, it is suspended, and `wtctl detach --yes` is run
- **THEN** the container and its volume are gone, and there is no warning

#### Scenario: Both leave the config
- **WHEN** the same environment is suspended, both are taken out of the config, and `wtctl attach` is run
- **THEN** it succeeds, and the container and its volume are gone

### Requirement: A resource inside one that is removed
When `attach` removes a resource that can stop, because its settings have changed or the config no longer has it, it SHALL also
remove every resource that is inside of it, and SHALL create each of these again that the config still has. This SHALL hold when
the settings of the inner resource are the same, and when that one is unfinished. Whether a resource is inside of another one SHALL
follow from where it was created.

#### Scenario: A port is added to the server
- **WHEN** the database `dev` is on a server in the Compose resource `stack`, a port is added to `ports` of `stack`, and
  `wtctl attach` is run
- **THEN** the command succeeds, and `dev` is an empty database on the new server

#### Scenario: The server keeps its data in a folder
- **WHEN** the server in `stack` keeps its data in a folder of the worktree, the environment is suspended, a setting of `stack` is
  changed, and `wtctl attach` is run
- **THEN** `dev` is an empty database on the new server

#### Scenario: One database takes its address from another
- **WHEN** `dev` is on a server in `stack`, `test` takes its server from `dev`, a setting of `stack` is changed, and `wtctl attach`
  is run
- **THEN** `stack`, `dev` and `test` are rebuilt

#### Scenario: The database moves to another server
- **WHEN** the same `stack` is taken out of the config, `dev` gets a server that wtctl does not run, `test` is as before, and
  `wtctl attach` is run
- **THEN** both databases are on that server, and `stack` is gone

#### Scenario: A server that wtctl does not run
- **WHEN** `dev` is on a server that wtctl does not run, `test` takes its server from `dev`, a setting of `dev` is changed, and
  `wtctl attach` is run
- **THEN** `dev` is rebuilt, and `test` keeps its data

#### Scenario: Attach is cut short
- **WHEN** a setting of `stack` is changed, `wtctl attach` removes `dev` and `stack` and fails to create `stack`, the cause is gone,
  and `wtctl attach` is run again
- **THEN** the command succeeds, and both are ready

#### Scenario: The hooks
- **WHEN** `after-create` of the namespace of `dev` migrates the database, a setting of `stack` is changed, and `wtctl attach` is run
- **THEN** `after-create` runs again, after `dev` was created

### Requirement: Why a resource inside another one is new
When `attach` has rebuilt a resource because of the one that it was inside of, the output SHALL say that it is new, without what it
held before, and SHALL name the other one as the reason. In JSON, its `action` SHALL be `rebuilt`.

#### Scenario: The reason
- **WHEN** a setting of `stack` is changed, `dev` is inside of it, and `wtctl attach` is run
- **THEN** the output says that `dev` was created from scratch, and names `stack` as the reason

#### Scenario: Attach fails after the removal
- **WHEN** the same is run, and `stack` cannot be created
- **THEN** a warning says that `dev` was removed, and names `stack` as the reason
