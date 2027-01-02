# wtctl

wtctl (worktree control) gives every git worktree its own complete development
environment, so several coding agents or developers can work on one repository
in parallel without colliding.

> **Status: early development.** There is no release yet, and anything may
> still change. The commands that this README shows work today in a wtctl that
> you [build from source](#building-from-source). The [roadmap](#roadmap) also
> holds what is planned.

Website: [wtctl.dev](https://wtctl.dev)

## Why

Git worktrees isolate code only. Ports, databases, env files, containers and
build caches still belong to the machine, so two worktrees of one project fight
over them. Two agents running the same test suite at the same time will write
to the same database and bind the same port.

wtctl manages everything that must differ between two environments, for any
stack.

## What it will do

- **Worktree environments.** Each worktree gets its own resources: databases,
  ports, environment variables, containers and cache directories. An
  environment is attached to a worktree any tool created, such as Claude Code
  or plain git.
- **One server for everything on the machine.** A background server keeps a
  registry of every project, worktree, environment and port, so ports and names
  are unique across projects. You start it once, or have it start at login; the
  CLI never starts it for you. The CLI does the work you ask for, in your own
  shell. The environment of a deleted worktree stays listed until you remove it,
  because the server cannot tell a deleted worktree from one that was moved.
- **Built-in adapters.** Each kind of resource has an adapter that can create
  and remove it. There is one for Postgres and one for Docker Compose.
- **One project config.** A committed `wtctl.toml` or `wtctl.yaml` declares
  resources and variables. In a monorepo, each app is a namespace with
  its own resources and variables, and can keep them in a config in its own
  folder.
- **Managed variables.** wtctl owns every environment variable the app reads,
  so nothing is hard-coded. `wtctl exec` and `wtctl shell` supply them, and
  wtctl writes them into a file such as `.env` for tools that read one.
- **Hooks.** [Your own scripts](#hooks) run before and after wtctl creates an
  environment, and before and after it destroys one. They migrate and seed a new database,
  restore a saved copy of one, or do whatever else your project needs. They are
  files in `.wtctl/hooks`, committed with your code.
- **Leasing.** [`wtctl lease`](#worktrees-that-stay-warm) hands you a worktree
  from a pool, and creates one when none is free. Worktrees are reused, so
  dependencies and build caches stay warm.
- **Agent support.** Every command can print machine-readable output, and wtctl
  installs [a skill](#teach-your-coding-agents) that teaches coding agents to
  use it.

wtctl does not start or supervise your application. You start the app as you
would in any repository. wtctl does start backing services, such as a database,
when an environment needs its own.

## Install

This works from the first release on. Until then, [build wtctl from
source](#building-from-source).

```sh
curl -fsSL https://wtctl.dev/install.sh | sh
```

The script puts wtctl into `~/.local/bin`, on Linux and macOS, and needs no `sudo`.
Run it again to upgrade: it stops a running server, and starts the new one. If you have
the newest version, it changes nothing.

`wtctl status` says when there is a newer version. For that, the server asks GitHub once a
day, and sends nothing about you or your projects. To turn it off, write
`version_check: false` into `~/.config/wtctl/settings.yaml`, or `wtctl/settings.yaml` in
`$XDG_CONFIG_HOME`. If you set that variable after you turned auto-start on, run
`wtctl server auto-start on` once more.

After a restart of the machine, wtctl is still there, but its server does not run by
itself. To have it start each time you log in, run this once:

```sh
wtctl server auto-start on
```

`WTCTL_VERSION=v0.1.0` in front of `sh` installs that version, and
`WTCTL_INSTALL_DIR=/some/folder` uses another folder.

## A database for each worktree

wtctl gives each worktree a database of its own on a Postgres server that
already runs, natively or in a container. It calls `psql`, which has to be
installed, and uses the server that `psql` reaches in your shell. This goes in
`wtctl.yaml`, next to the ID that `wtctl init` gave your project:

```yaml
project: w8n3r6ty
namespace: root
resources:
  dev: { kind: postgres }
  test: { kind: postgres }
variables:
  DATABASE_URL: ${resource.dev.URL}
variants:
  test:
    variables:
      DATABASE_URL: ${resource.test.URL}
```

The second database is for the tests.
[Other values for tests](#other-values-for-tests) says how they get it.

To name the server in the config, add `server` with any of `host`, `port`,
`user` and `password`. The config is committed, so store the password with
`wtctl vault set PG_PASSWORD`:

```yaml
resources:
  dev:
    kind: postgres
    server: { host: localhost, port: 5433, user: postgres, password: "${vault.PG_PASSWORD}" }
```

The user has to be a superuser, and the server Postgres 13 or newer.

```sh
wtctl attach                                  # creates the databases
wtctl exec sh -c 'psql "$DATABASE_URL"'       # runs a program with the variables
wtctl rotate                                  # new passwords, same data
wtctl detach                                  # removes the databases
```

A database starts empty. Migrate and seed it with `wtctl exec`, or let
[hooks](#hooks) do it in every new worktree. Your app has to take the address from
its variables. Besides `URL`, a database has `HOST`, `PORT`, `NAME`, `USER` and
`PASSWORD`. A framework that creates and deletes its test database itself, as Django
does, needs no second one: it makes the name from that of `dev`, which differs in each
worktree. Do not point it at one that wtctl made, because it would delete it. wtctl
never deletes a database that your app created. It then leaves the role there too, and
says so.

## Services from your Compose file

If a Compose file describes your databases, caches and brokers, wtctl gives each
worktree its own copy of them. The file stays as it is. Two worktrees do not clash,
because wtctl replaces its host ports and the names that it fixes for containers,
networks and volumes. It calls `docker compose`, which has to be installed, in
version 2.26.0 or newer.

```yaml
project: w8n3r6ty
namespace: root
resources:
  stack:
    kind: compose
    file: compose.yaml
    ports:
      db: { service: postgres, port: 5432 }
variables:
  COMPOSE_PROJECT_NAME: ${resource.stack.PROJECT}
  DATABASE_URL: postgresql://postgres:postgres@localhost:${resource.stack.ports.db}/app
```

`ports` gives a name to each port that your app needs, and wtctl picks the port of
the machine. Only this machine reaches it. **A port that `ports` does not name is not
published**, whatever the Compose file says.

```sh
wtctl attach                                  # starts the services, and waits until they are healthy
wtctl exec docker compose logs postgres       # the logs of this worktree
wtctl detach                                  # removes them with their volumes
```

Give your services health checks, so that `attach` waits until they can be used. Of a
service without one, wtctl only checks that it still runs after two seconds.

When the services have stopped, such as after a restart of the machine, or when the
Compose file has changed, run `wtctl attach` again. The volumes keep their data.

- **Leave the app itself out.** `services: [postgres, redis]` starts only these, with what
  they depend on. Also leave out a service that does its work and ends, unless another one
  waits for it with `service_completed_successfully`.
- **Give values to the Compose file** with `environment`, as in
  `environment: { API_KEY: "${vault.API_KEY}" }`. They count more than those of your shell
  and of the `.env` beside the file. wtctl keeps them all in the vault, and does not show
  them in messages. When only a value changes, `wtctl attach` keeps the volumes.
- **Several files:** wtctl reads the one that you name, and no `compose.override.yaml`. Name
  a file that includes both:
  `include: [{ path: [compose.yaml, compose.override.yaml] }]`.
- **Use `docker compose` only to look**, as with `logs`, `ps` and `exec`. `up` would use the
  ports of the file, and `down --volumes` can delete a volume of yours to which the file
  gives a name.
- **A changed setting of the resource starts afresh.** When you change `ports`,
  `services` or the names in `environment`, `wtctl attach` creates the services again, without
  their data. The same goes for a value that gets another reference, such as `${vault.KEY}` in
  place of `${shell.KEY}`. A `postgres` resource on one of these services is created again too, and
  the [hooks](#hooks) fill it.
- **A password can be read only once.** The Postgres image takes `POSTGRES_PASSWORD` only
  while its volume is empty, so after `wtctl rotate` the server still has the old one. A
  fixed password is good enough here, because the server belongs to one worktree and only
  this machine reaches it. With a generated one, run `wtctl detach` and `wtctl attach`
  after `wtctl rotate`.

Two worktrees still clash over what wtctl does not replace: a fixed subnet, a service with
`network_mode: host`, and a folder that is mounted by an absolute path.

### Stop what you do not need right now

The containers of every worktree take memory, also of one that nobody has touched for
days. Suspending stops them. Their data and their ports stay:

```sh
wtctl suspend                                 # the current worktree
wtctl suspend login-page                      # the worktree with this branch
wtctl suspend --others                        # every worktree but the current one
wtctl status --all                            # which are suspended, and when each was last used
```

`wtctl attach`, `wtctl exec`, `wtctl shell` and `wtctl rotate` start them again and wait until
they can be used. So does `wtctl detach` when it has a `before-destroy` hook to run. For an app
that you start without `wtctl exec`, run `wtctl attach` first.

- **wtctl never suspends anything on its own**, because it cannot tell whether you still need
  it. An app that is running loses its database, also in the worktrees that `--others` reaches.
- **Only `wtctl attach` applies a change of the Compose file.** The other commands start the
  containers as they were.
- **Use `restart: unless-stopped`** and not `restart: always`. With `always`, Docker starts the
  containers again when it starts itself, also suspended ones.
- A database on a Postgres server that you run yourself goes on. wtctl does not stop your server.

## Env files

`wtctl exec` gives a program its variables. For a tool that reads them from a
file, or that you start without `wtctl exec`, name the file in the config. The
path starts at the folder of the app:

```yaml
project: w8n3r6ty
namespace: root
env_files: [.env]
variables:
  PORT: { generate: port }
  APP_URL: http://localhost:${PORT}
  STRIPE_KEY: ${vault.STRIPE_KEY}
```

`wtctl attach` and `wtctl rotate` write every variable of the app into the file,
with its final value. **They replace the whole file, also one that you wrote.**
Before you add `env_files`, move what you need from your `.env` into `variables`,
or into the vault with `wtctl vault set`. The file holds secrets, so add it to
`.gitignore`. It stays there after `wtctl detach`.

After a change to the config or the vault, run `wtctl attach` again. The few
values that such tools do not all read in the same way, such as one with both
kinds of quotes, are left out with a warning.

## Other values for tests

A variant gives other values to the same variables. It lists only what differs,
and has everything else from the app:

```yaml
project: w8n3r6ty
namespace: root
env_files: [.env]
resources:
  dev: { kind: postgres }
  test: { kind: postgres }
variables:
  PORT: { generate: port }
  APP_URL: http://localhost:${PORT}
  DATABASE_URL: ${resource.dev.URL}
  LOG_LEVEL: debug
variants:
  test:
    env_files: [.env.test]
    variables:
      PORT: { generate: port }
      DATABASE_URL: ${resource.test.URL}
      LOG_LEVEL: warn
```

```sh
wtctl exec npm run dev                   # the default values
wtctl exec --variant test npm test       # the values of the variant `test`
```

**Without the flag, the tests use the database of the app, and can empty it.** To be
safe, give the test database a variable of its own, such as `TEST_DATABASE_URL`, and let
the test settings of your app read that.

`wtctl env` and `wtctl shell` have the same flag. In the variant, `APP_URL` has
the port of the variant, because `${PORT}` is always the value of the variant
that is used. `${root.PORT}` is the default value everywhere, and
`${root.test.PORT}` that of the variant.

**A generated value is shared unless the variant has a generator too.** Without
its own `PORT`, the tests would run on the port of the app. `wtctl rotate`
replaces the values of the app and of all its variants.

## Hooks

A new environment has empty databases. Hooks are scripts of your project that
wtctl runs at the right moment, so that every worktree is ready to use. They are
in `.wtctl/hooks`, in the folder of the app, and `wtctl init` creates a folder for
each hook at the root:

```
.wtctl/hooks/
  before-create/
  after-create/
    10-migrate.sh
    20-seed.sh
  before-destroy/
  after-destroy/
```

| Hook | When it runs | What it is for |
| --- | --- | --- |
| `before-create` | Before `wtctl attach` or `wtctl lease` creates the resources | Writing a file that a container needs |
| `after-create` | When the resources are ready and the env files are written | Migrating and seeding a database |
| `before-destroy` | Before `wtctl detach` removes anything | Deleting what your steps have made elsewhere, such as a storage bucket |
| `after-destroy` | When the environment is gone | Deleting files that a container has left in the worktree |

Each file whose name starts with two digits and a hyphen is a step. The steps of a
hook run one at a time, in the order of their names. A step can be in any
language: its first line names the interpreter, and it has to be executable.
wtctl ignores other files, such as a `lib.sh` that several steps use.

```sh
#!/bin/sh
set -eu
npm run migrate
```

```sh
chmod +x .wtctl/hooks/after-create/10-migrate.sh
wtctl validate                                          # lists the steps, and finds mistakes
wtctl attach                                            # runs them, if they are due
wtctl exec .wtctl/hooks/after-create/10-migrate.sh      # runs one step by hand
```

A new worktree has no installed dependencies, such as `node_modules`. If a step needs
them, name their folder under `copy` in the config, as in `copy: [node_modules/]`, or
install them in an earlier step, such as `05-install.sh`.

Commit the steps. Every worktree runs those of its own branch, while the config
is that of the base branch.

A step runs in the folder of its app, with the variables that `wtctl exec` gives a
program. For those of a variant, call `wtctl exec` in the step, as in
`wtctl exec --variant test npm run migrate` for the database of the tests.

**In a repository with several apps, name the app.** The folder does not choose it.
Without `--namespace`, `wtctl exec` fails in the folder of an app other than the root
one, also in a step of it. For an app `api` in `apps/api`, this is right:

```sh
wtctl exec --namespace api --variant test npm run migrate            # in a step of api

cd apps/api                                                          # to run a step by hand
wtctl exec --namespace api .wtctl/hooks/after-create/10-migrate.sh
```

A step also has these variables:

| Variable | Value |
| --- | --- |
| `WTCTL_HOOK` | The name of the hook, such as `after-create` |
| `WTCTL_NEW_RESOURCES` | Only in `after-create`: the resources of the app that are new since the hooks last succeeded, such as `dev test` |
| `WTCTL_ENVIRONMENT` | The ID of the environment |
| `WTCTL_WORKTREE` | The folder of the worktree |
| `WTCTL_MAIN_CHECKOUT` | The folder of the main checkout |
| `WTCTL_BRANCH` | The branch, if the worktree is on one |

In `before-create`, a variable that needs a resource which is not there yet is not
set. In `after-destroy`, wtctl gives a step none of the app's variables, because
the environment is gone.

### When hooks run again

The create hooks of an app are due until all of their steps have succeeded in one
`wtctl attach`, also in a worktree that was attached before the app had hooks. They
run again, from the first step, when wtctl creates or rebuilds a resource of that
app, and in every new lease. A step that you add later does not run by itself
where the hooks have already succeeded. Run it there with `wtctl exec`.

What a step that fails does depends on the hook:

- **`before-create` and `after-create`:** `wtctl attach` stops and fails. The
  environment stays. Correct the step and run `wtctl attach` again, which starts
  from the first step.
- **`before-destroy`:** `wtctl detach` stops, and removes nothing. The next one
  starts from the first step.
- **`after-destroy`:** there is only a warning, because the environment is gone.

`--no-hooks` makes `wtctl attach`, `wtctl lease` or `wtctl detach` run no hooks this
once. Create hooks stay due, and the next `wtctl attach` runs them. What a destroy
hook would have deleted stays behind. `wtctl cleanup` never runs hooks, because the
worktree is gone.

### Every step has to be safe to run twice

This means two things: **the second run succeeds, and it does not destroy data that
somebody has worked with.** wtctl cannot check it, and a step that breaks the rule
does harm in two cases:

- A later step fails. The next `wtctl attach` runs the earlier ones again, on a
  database that they have already changed.
- One of two databases is rebuilt. All steps of the app run, also those for the
  other database, which may hold weeks of work.

| What a step does | How it stays safe |
| --- | --- |
| Migrates | The migration tool records what it has run. Do not use a command that resets the database |
| Seeds | It inserts only what is missing, as with `ON CONFLICT (email) DO NOTHING`, and deletes nothing first. A seed that cannot do this runs only while its tables are empty, and in one transaction |
| Restores a dump | Only into an empty database, and in one transaction |
| Creates something | It looks first, or uses a command such as `mkdir -p` |
| Deletes something | It succeeds when that is gone already, as `rm -f` does |

Run each new step twice with `wtctl exec` before you commit it. A step of a destroy
hook really deletes, so run the step that creates the thing again afterwards.

A seed, as `after-create/20-seed.sh`. The column in `ON CONFLICT` has to be unique,
so that the database can tell which rows are there. Without `ON_ERROR_STOP`, `psql`
would report success even when a statement fails:

```sh
#!/bin/sh
set -eu
psql "$DATABASE_URL" -X -v ON_ERROR_STOP=1 <<'SQL'
INSERT INTO users (email, name) VALUES
  ('ada@example.com', 'Ada'),
  ('grace@example.com', 'Grace')
ON CONFLICT (email) DO NOTHING;
SQL
```

A dump that all worktrees share, as `after-create/05-restore.sh`. It comes before
the migrations, because the database is no longer empty after them:

```sh
#!/bin/sh
set -eu
tables=$(psql "$DATABASE_URL" -XAtc \
  "select count(*) from pg_tables where schemaname = 'public'")
if [ "$tables" = 0 ]; then
  pg_restore --single-transaction --no-owner \
    -d "$DATABASE_URL" "$HOME/.cache/shop/golden.dump"
fi
```

With one transaction, a restore that is cut short leaves no tables, and the next
run starts over. Without it, the next run would take a part of the dump for all of
it. If your app keeps its tables in another schema than `public`, change the
condition. Do not delete the dump in a destroy hook, because other worktrees need
it.

A folder that the app needs, as `before-create/10-folders.sh`:

```sh
#!/bin/sh
set -eu
mkdir -p data/uploads
```

And its counterpart, as `after-destroy/10-folders.sh`:

```sh
#!/bin/sh
set -eu
rm -rf data
```

## Worktrees that stay warm

`wtctl attach` works in a worktree that you or a tool created. With
`wtctl lease`, wtctl hands you one itself, on the branch you name and with its
environment. The config has to be committed on the base branch.

```sh
wtctl lease login-page                     # on the new branch login-page
wtctl lease login-page --from release-2    # start from another branch than the base branch
wtctl status --all                         # which are leased, free or unfinished
wtctl detach                               # run it there: the worktree is free again
```

A branch that exists already, here or on `origin`, is checked out as it is.
wtctl does not fetch, so run `git fetch` first for the newest state.

`wtctl detach` removes the environment and lets go of the branch. The folder
stays, and the next `wtctl lease` uses it again. What git ignores is still there,
such as `node_modules` and build caches, so an install has little left to do.

The pool grows with every `wtctl lease` that finds no free worktree. To set a maximum
for this machine, write it into your own settings, `~/.config/wtctl/settings.yaml`, or
`wtctl/settings.yaml` in `$XDG_CONFIG_HOME`:

```yaml
pool:
  max_size: 5
```

It counts for each repository on its own. When the pool is full, `wtctl lease` fails
and says how many worktrees are leased and how many have unfinished work. It removes
none. wtctl only reads this file. A mistake in it stops `wtctl lease` and no other command,
and wtctl then does not look for a newer version.

wtctl never deletes your work. A worktree with uncommitted changes, or with
commits that are on no branch, is not handed out until you have dealt with them.
To delete a free worktree, use `git worktree remove`.

The worktrees are in `.wtctl/local/worktrees` in the main checkout. This has two
consequences:

- **`git clean -ffdx` in the main checkout deletes all of them, with their
  uncommitted work.** With a single `f`, as in `git clean -fdx`, git leaves them
  alone.
- Node finds the `node_modules` of the main checkout as long as a worktree has
  none of its own. To give each new worktree its own from the start, list it in the
  config, and `wtctl lease` copies it from the main checkout:

```yaml
copy: [node_modules/]
```

Or let new worktrees go into a folder beside the repository, which avoids both. The
path starts at the main checkout:

```yaml
worktree_folder: ../shop-worktrees
```

`git clean -fdx` in a leased worktree also deletes what wtctl keeps there, and the
worktree then leaves the pool. Run `wtctl detach` first.

## Teach your coding agents

wtctl carries an agent skill. With it, an agent such as Claude Code or Codex
attaches its worktree, runs the app and its tests through wtctl, and leaves the
environment in place until you say that the task is finished. Install it once on
your machine, for every project:

```sh
wtctl skill install                          # tick your agents in a list
wtctl skill install --agents claude,codex    # or name them; this removes none
wtctl skill remove --agents codex            # or --all
```

The skill goes into the folders in your home folder where agents look for skills,
such as `~/.claude/skills/wtctl`. Many agents share `~/.agents/skills`, so what is
installed for one of them is there for all. `wtctl skill install --help` lists the
names. For an agent that is not among them and reads the shared folder, use
`other`.

After an upgrade of wtctl, the skill is brought up to date when the server is
started again, as by `wtctl server restart`. **Changes that you made to the file
are then lost.** To keep a version of your own, remove the line `generated-by`
from it. wtctl then leaves the file alone.

### Agents without the skill

`wtctl init` also adds a short instruction to `AGENTS.md`, which most coding agents
read in every session. An agent then attaches its worktree also where nobody has
installed the skill, whichever tool created the worktree. Commit it with the config.

- **It is a block between two marks**, `<!-- wtctl:start -->` and `<!-- wtctl:end -->`.
  Everything else in the file stays as it is. Edit the text between the marks as you
  like, because wtctl never changes a block that is there. To have no text, keep the
  marks with nothing between them, or run `wtctl init --no-agent-instructions`.
- **In a project that has a config**, run `wtctl init` once more to get it.
- **Claude Code** reads `AGENTS.md` only when it finds no `CLAUDE.md`. If the project
  has one, at its root or in `.claude`, it gets the block too, unless it imports
  `@AGENTS.md` or git ignores it. If you have a `CLAUDE.local.md`, write `@AGENTS.md`
  into it.
- **Gemini CLI** reads `GEMINI.md`. Let it read `AGENTS.md` too, in
  `.gemini/settings.json`:

  ```json
  { "context": { "fileName": ["AGENTS.md", "GEMINI.md"] } }
  ```

- **A link to another file** is not followed. If `AGENTS.md` is a link to
  `docs/AGENTS.md`, for example, copy the block into that file.
- **Some files hide `AGENTS.md`** from an agent: `WARP.md` from Warp,
  `AGENTS.override.md` from Codex, and older ones such as `.rules` and `.cursorrules`
  from Zed. If your project has one of them, copy the block into it.

### Attach before the agent starts

An agent can overlook an instruction. Some tools run a command of yours by
themselves when they create a worktree, and with `wtctl attach` as that command, the
environment is there before the agent starts. The command needs a running server,
and not every tool shows that it failed, so have the server start at login:
`wtctl server auto-start on`.

**Claude Code**, in `.claude/settings.json`. This runs at the start of each new
session, also in the main checkout. Subagents that get a worktree of their own start
no session, and go by the instruction in `AGENTS.md`.

```json
{
  "hooks": {
    "SessionStart": [
      {
        "matcher": "startup",
        "hooks": [{ "type": "command", "command": "wtctl attach" }]
      }
    ]
  }
}
```

Do not use the hook `WorktreeCreate` for this. It takes the place of
`git worktree add`, and would have to create the worktree itself.

**Codex**, in the desktop app: add a local environment for the project in the
settings, with `wtctl attach` as its setup script, and choose that environment when
you start a chat in a worktree. The app keeps it in `.codex`, which you can commit.

**Cursor**, in `.cursor/worktrees.json`:

```json
{ "setup-worktree": ["wtctl attach"] }
```

**OpenCode** keeps the command with its own data on your machine, for each project:

```sh
opencode api get /api/project    # shows the ID of each project
opencode api patch /api/project/ID --data '{"commands":{"start":"wtctl attach"}}'
```

**Zed**, in `.zed/tasks.json`:

```json
[
  {
    "label": "wtctl attach",
    "command": "wtctl",
    "args": ["attach"],
    "cwd": "$ZED_WORKTREE_ROOT",
    "hooks": ["create_worktree"]
  }
]
```

If one of these files exists already, add the entry to what is in it.

**None of this removes an environment.** When a tool deletes a worktree, its
databases and containers stay. `wtctl status --all` shows the environment that is
left, and `wtctl cleanup ID` removes it. To avoid that, run `wtctl detach` in the
worktree before the tool deletes it.

## Roadmap

The order is planned and may change. The
[product requirements](docs/prd.md) hold the detail.

| Phase | What it delivers |
| --- | --- |
| 1. Core | The server with its registry and encrypted vault, environments attached to worktrees, the project config with namespaces, managed variables, ports and names, cache copying, the CLI, the agent skill, and a Postgres adapter. |
| 2. Leasing, hooks and namespace subsets | Reusable worktrees with `wtctl lease`. Your own scripts when an environment is created and destroyed. Attaching only some of a monorepo's namespaces. |
| 3. Docker and Compose | Per-environment containers and Docker Compose projects. |
| 4. Saving resources | Stopping the containers of worktrees that you do not need right now, and starting them again with their data. |

More adapters are added after phase 1 as demand shows.

Linux and macOS are both supported from the first release, and WSL2 is
supported as Linux. Native Windows has no date yet.

## Risks to know about

- **Hooks run automatically.** Hooks run with your permissions and no approval
  prompt. Running wtctl in an unfamiliar repository executes its scripts, and
  an agent that edits a hook can run code outside its own restrictions.
- **Secrets are not hidden from agents.** wtctl keeps secrets from being
  committed, leaking between environments, or being read by other users. It
  does not hide an environment's secrets from the agent working in that
  worktree, or from any process running as the same user.

- **An app can reach every database on the server.** The role that wtctl makes
  for a database is a superuser, so that frameworks can create databases and
  install extensions. An app gets only the address of its own database, but with
  that role it can change and delete every other one on the same server. Use a
  server that holds nothing but development data.

wtctl's secrets handling is for local development only.

To report a security vulnerability, see [SECURITY.md](SECURITY.md).

## Related tools

Each of these covers part of the same problem:

- [Worktrunk](https://github.com/max-sixty/worktrunk) manages worktrees and
  runs hooks.
- [workz](https://github.com/rohansx/workz) and
  [Binky](https://github.com/andreisilva1/binky) add ports, env files and
  databases.
- [Treehouse](https://github.com/kunchenguid/treehouse) pools worktrees to keep
  caches warm.
- [Coasts](https://coasts.dev/) runs a whole Docker Compose environment per
  worktree.

wtctl combines environments attached to worktrees any tool created, built-in
adapters behind one server that records everything on the machine, and a pool
of reusable worktrees.

## Building from source

wtctl is written in Rust and needs a recent stable toolchain. It also needs a C
compiler, such as GCC or Clang, because SQLite is compiled into it. The tests,
and every command that works on a worktree, run `git`.

```sh
git clone https://github.com/wtctl-dev/wtctl.git
cd wtctl
cargo build
cargo test
scripts/test-postgres.sh    # needs Docker and psql
scripts/test-apps.sh        # needs Docker with Docker Compose, psql, uv, Elixir and Node
cargo test --features test-compose --test compose    # needs Docker with Docker Compose
```

## Website

The source of [wtctl.dev](https://wtctl.dev) is in [`website/`](website). It
is an [Astro](https://astro.build) site and uses pnpm.

```sh
cd website
pnpm install
pnpm run dev
```

## Contributing

wtctl is open source, and
[issues](https://github.com/wtctl-dev/wtctl/issues) and
[discussions](https://github.com/wtctl-dev/wtctl/discussions) are welcome. Code
contributions and pull requests are not accepted at this time. See
[CONTRIBUTING.md](CONTRIBUTING.md).

The [constitution](docs/constitution/README.md) holds the principles the
project is run by.

## License

[MIT](LICENSE)
