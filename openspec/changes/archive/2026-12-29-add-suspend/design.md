# Design

## Context

`attach` already starts what has stopped, through the operation `start` of each adapter. Nothing stops a resource
without removing it, and `exec` and `shell` never look at resources.

What was tried with Docker Compose 5.1.3:

- `docker compose -p NAME stop` needs neither the Compose file nor the worktree. The containers and volumes stay.
- A second `stop`, and one for a project that is not there, succeed.
- `up` afterwards starts the same containers, with the data in the volumes.
- `up --no-recreate`, without `--build`, starts the same containers also when the Compose file and the Dockerfile have
  changed since. It creates containers again that were deleted, and does not start a service that is no longer in the file.
- `docker compose up` goes on when the program that started it is killed. So does `stop`.

## Goals / Non-Goals

**Goals:**

- Suspending loses nothing, and can be repeated from any point at which it was cut short.
- A command that resumes an environment runs only once everything is up, also when several start at once.
- An adapter only has to know how to stop and resume a resource, and never whether somebody uses it.

**Non-Goals:**

- Finding out whether an environment is idle.
- Finding out whether containers run. wtctl asks Docker only when it starts or stops something.

## Decisions

### 1. The registry says that an environment is suspended, before anything stops

An environment gets a suspension, with the time at which it began and whether it is finished:

1. The server records an unfinished suspension.
2. The adapters stop the resources.
3. The server records that it is finished.

This is the order in which resources are created too: recorded first. After a crash, the record says at worst that
something may have stopped when nothing has. Resuming then starts what runs already, which does no harm. The other
order would leave stopped containers that nobody starts.

Resuming goes the other way round:

1. The server records that the suspension is unfinished again. The time at which it began stays.
2. The adapters start the resources.
3. The server deletes the record.

So a finished suspension always means that wtctl has left nothing running. When one of two resources cannot be started,
the environment stays suspended, and the next command tries again. If the record still said that the suspension is
finished, `status` would hide that the other resource runs.

*Alternative:* no record, and `exec` always asks Docker. Every `exec` would take a second or more, also with everything
running, and an agent runs hundreds of them.

*Alternative:* a third state of each resource. All of them stop and start together, and a stopped resource is still
ready: it is there with its data. `add-resource-start` decided so.

### 2. A lock for each environment

Compose must not start and stop one project at the same time: `up` sees a container that still runs, and a moment later
it is stopped. So whoever starts or stops the resources of an environment holds a lock on the file
`locks/<environment>` in the state directory. The operating system frees it when the process ends.

| Command | When it holds the lock |
| --- | --- |
| `suspend` | From before the record until everything has stopped. |
| `exec`, `shell` | Only when the server says that the environment is suspended, until it is resumed. |
| `attach`, `lease` | From before they read the values until the resources are set up. Not during hooks, whose steps can call `wtctl exec`. |
| `rotate` | While it resumes the environment and renews resources. |
| `detach` | While it resumes the environment for its steps, and again while it removes the resources. Not during hooks. |
| `cleanup` | While it removes the resources of the environment. |

Without the lock in `detach` and `cleanup`, an `exec` that resumes could start containers that were just removed, and
nobody would know of them any more.

`attach` takes the lock before it reads the generated values. Otherwise it could wait for a `rotate`, and then put the
old values back into the containers. When steps of `before-create` run, it lets go of the lock, and afterwards reads
everything again.

Whoever had to wait asks the server again. So of ten `exec` that start at once, one starts the containers, and the
others find them running. A command says on standard error that it waits.

`docker` goes on when the command that started it is killed. So whoever holds the lock lets the programs that it starts
hold it too, as `detach` does with its own lock. `exec` and `shell` let go of it before they become the program of the
user, which would otherwise hold it for as long as it runs.

The server deletes the file with the environment. Whoever waited for it learns from the server that the environment is
gone.

The server itself still holds nothing between requests, and commands in different worktrees never wait for each other.

*Alternative:* the lock in `.wtctl/local`. `cleanup` needs it too, and has no worktree. `detach` deletes that folder.

*Alternative:* a state `suspending` in the registry, for which others wait. When the command that suspends is killed,
nobody would end it.

`wtctl suspend` fails in a step of a hook and while `detach` works in the worktree, as `attach` does, and with the same
checks. It would take away what the next step needs.

### 3. The operation `stop`

`stop` gets the record alone, as `remove` does, so it works without a worktree and without values. It succeeds when
nothing runs. An adapter says with a constant whether its resources can stop at all. `postgres` cannot, and gets no
code. An environment without a resource that can stop is never suspended, so `status` does not claim that it is, and
`exec` has nothing to do for it.

Resources stop in the reverse of the order in which they start. When one fails, the others are stopped all the same,
and the command fails at the end. The suspension stays unfinished then.

Unfinished resources are stopped too, because a service that never became healthy still has containers.

For `compose`, it is `stop` with the name of the project. Each container gets the time to end that its file gives it,
or ten seconds.

### 4. Resuming

`attach` starts every ready resource already, with the operation `start`. It only has to change the record of the
suspension before and after that.

`exec` and `shell` do less, and so do `rotate` and `detach` before they go on. They start the resources that are ready,
with a new operation, `resume`, from what is recorded and in the same order as `attach`. They create no resource, remove
none and apply no change of the config. They do not touch an unfinished resource, and warn about it, because only
`attach` may finish it. They also pass over a resource whose namespace the config no longer has: there is no folder for
it, and the next `attach` removes it.

`rotate` resumes first and then renews. Renewing alone would start some containers and leave the others stopped.

When steps of `before-create` are due, `attach` resumes in the same way before them, because they can need a resource
that was there before. If that fails, it warns and goes on: a changed setting can be the very thing that puts it right,
and `attach` starts or rebuilds every resource after the steps anyway.

`attach` also resumes in this way before it checks, creates or removes a resource that uses one which stays. Such as a
new database on a server in a container: `attach` checks it before it changes anything, and that needs the server. A
failure is a warning here too. Everything else starts only once all checks have succeeded.

`detach` without steps resumes nothing, so it cannot reach a database on a server in a stopped container. It tries, and
does not warn when that fails, because the database goes with the volume of the server. For this, an adapter says which
of its settings name the place of a resource, and the record of a resource names the other resources that such a setting
uses. It tries also when the server runs, because the data can be in a folder or in an external volume, which stays.

*Alternative:* resuming for `detach` too. It would start containers only to delete them.

`resume` starts a resource as it was when it was stopped. By default it does nothing, which is right for a kind that
cannot stop. It gets the same as `start`, and fails like it when the data is gone.

For `compose`, the data is gone when there is neither a container nor a volume any more. A project without volumes looks
the same after `docker container prune`, and has lost nothing. So wtctl then asks Compose whether a service has a volume,
and Docker whether an image asks for one. Only if one does, it fails. It fails too when the image is not there, because
nobody can tell then.

For `compose`, `start` is `up` with `--build` and `--remove-orphans`, and `resume` is `up --no-recreate` without those
two. After a change of the branch, `wtctl exec npm test` therefore does not build an image, replace a container or remove
a service. Only `attach` does, and `rotate` for a resource that it renews. An image that is missing is built all the
same, and a container that is missing is created from the file as it is by now, also that of a new service. A service that
is no longer in the file stays stopped until `attach` removes it.

*Alternative:* `start` for all. `exec` would apply a change of the Compose file, although it applies none of the config.
A build can also take minutes, and need the network.

*Alternative:* `docker compose start`, which starts the containers as they are. It fails when somebody has deleted the
stopped containers, which `docker system prune` does. `up` creates them again from the file, and the volumes still have
the data.

### 5. What the commands say

`suspended` is `null` or an object in JSON, with `since` and `finished`. One nullable object cannot contradict itself,
as a flag and a time could.

`exec` prints one line on standard error before it starts anything. Otherwise nobody would know why a test takes ten
seconds longer.

The warning of `env` has the name `environment` in JSON. So far, every warning there was named after a variable without a
value, and `exec` removes these variables from what the program gets. This one is kept apart from them.

### 6. Only on request

The first plan was that the server suspends environments that are idle. Nothing tells reliably whether one is:

- A dev server that is needed and one that was forgotten look the same. Both wait most of the time.
- An app can hold connections to its database in a pool for as long as it runs, or close them while the app is still
  needed. So their number says nothing.
- Asking each adapter whether its resource is used would make every adapter harder to write, for an answer that is still a
  guess.

*Alternative:* suspending only when no program runs in the folder of the worktree. It needs nothing of the adapters. But
an open editor or shell is enough to prevent it, so it would seldom do anything, for a scan of all processes and a server
that runs `docker`.

### 7. Other worktrees

Whoever wants memory back is seldom in the worktree that uses it. So `wtctl suspend` takes a branch, as `lease` does, and
finds the worktree through git. `status --all` shows the branches. In a worktree without one, the command has to be run
there. `--others` takes all worktrees that git lists for the repository, apart from the current one, and passes over those
without an environment.

It goes through them one after the other. When something fails in one, it goes on with the next, and fails at the end.

`--others` does not ask, although programs in those worktrees lose their database. No data is lost, and `wtctl attach`
starts everything again. The flag says what it does. The agent skill forbids it unless the user asks for it.

Suspending is not a use of the environment. It would hide when somebody last worked there. `status --all` shows this time
for each worktree, which the server records already.

### 8. Platforms

The lock is `flock` on Linux and macOS, through the standard library, which has the equivalent for Windows. Nothing else
differs.

### 9. Tests

The fake adapter of the orchestrator can stop and start already. Races are tested there, with two commands on one
registry. The Compose tests check that data and ports survive a suspension.

## Risks / Trade-offs

- [An app that was started before, or that is started without wtctl, loses its database] → Only on request. `env`
  warns, `status` says so, and `wtctl attach` resumes.
- [Another program takes the port of a stopped container] → The server still gives it to no other environment. Resuming
  fails and names the reason, and works once the port is free.
- [Docker starts containers with `restart: always` when it starts itself, also stopped ones] → They run while wtctl
  calls the environment suspended. Resuming works as before, and `wtctl suspend` stops them again. The README names
  `unless-stopped`.
- [Databases that somebody forgets go on running] → Accepted. `status --all` shows the last use, and `--others` stops them
  all.
- [After a change of the Compose file, `exec` resumes the old containers] → As with a changed setting, until the next
  `attach`.
- [`exec` can still build an image or create a container when it resumes] → Only one that somebody has deleted.
- [`detach` leaves a database behind without a warning when the environment is suspended, and its server keeps the data in
  a folder or an external volume] → Accepted. Nothing uses it any more. In an environment that runs, it is dropped.
- [`detach` waits for a `suspend` that runs] → For as long as the containers take to end. It says so.
- [Two runs of `attach` in one worktree now wait for each other] → They would create the same resources anyway.
