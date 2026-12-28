# wtctl

wtctl (worktree control) gives every git worktree its own complete development
environment, so several coding agents or developers can work on one repository
in parallel without colliding.

> **Status: early development.** There is no release yet, and anything may
> still change. The commands that this README shows work today in a wtctl that
> you [build from source](#building-from-source). The list of what wtctl will
> do also holds what is planned, such as hooks.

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
- **Hooks.** Your own scripts run before and after wtctl creates an environment,
  and before and after it destroys one. They migrate and seed a new database,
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

A database starts empty, so run your migrations with `wtctl exec`. Your app has
to take the address from its variables. Besides `URL`, a database has `HOST`,
`PORT`, `NAME`, `USER` and `PASSWORD`. If a framework names its test database
itself, point it at the one that wtctl made. wtctl never deletes a database that
your app created. It then leaves the role there too, and says so.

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
  place of `${shell.KEY}`.
- **A password can be read only once.** The Postgres image takes `POSTGRES_PASSWORD` only
  while its volume is empty, so after `wtctl rotate` the server still has the old one. A
  fixed password is good enough here, because the server belongs to one worktree and only
  this machine reaches it. With a generated one, run `wtctl detach` and `wtctl attach`
  after `wtctl rotate`.

Two worktrees still clash over what wtctl does not replace: a fixed subnet, a service with
`network_mode: host`, and a folder that is mounted by an absolute path.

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

`wtctl env` and `wtctl shell` have the same flag. In the variant, `APP_URL` has
the port of the variant, because `${PORT}` is always the value of the variant
that is used. `${root.PORT}` is the default value everywhere, and
`${root.test.PORT}` that of the variant.

**A generated value is shared unless the variant has a generator too.** Without
its own `PORT`, the tests would run on the port of the app. `wtctl rotate`
replaces the values of the app and of all its variants.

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

## Roadmap

The order is planned and may change. The
[product requirements](docs/prd.md) hold the detail.

| Phase | What it delivers |
| --- | --- |
| 1. Core | The server with its registry and encrypted vault, environments attached to worktrees, the project config with namespaces, managed variables, ports and names, cache copying, the CLI, the agent skill, and a Postgres adapter. |
| 2. Leasing, hooks and namespace subsets | Reusable worktrees with `wtctl lease`. Your own scripts when an environment is created and destroyed. Attaching only some of a monorepo's namespaces. |
| 3. Docker and Compose | Per-environment containers and Docker Compose projects. |
| 4. Unattended work | Taking back worktrees whose session ended, and suspending and releasing idle environments. |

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
