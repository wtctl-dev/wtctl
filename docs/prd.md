# wtctl: product requirements

This document says who wtctl is for, what it must do, and in what order it is
built. Every OpenSpec change starts from it: a proposal cites the requirements
it delivers by their IDs.

- The [constitution](constitution/README.md) holds the principles. Where this
  document disagrees with it, the constitution is right.
- `openspec/specs/` describes behaviour that has been agreed in detail and
  built. This document describes what is wanted, including what is not built
  yet.
- How a requirement is met is decided in the design of its OpenSpec change,
  not here.

## Contents

1. [The problem](#1-the-problem)
2. [Users](#2-users)
3. [Scope](#3-scope)
4. [How wtctl is used](#4-how-wtctl-is-used)
5. [Concepts](#5-concepts)
6. [Architecture](#6-architecture)
7. [Requirements](#7-requirements)
8. [Qualities](#8-qualities)
9. [Known risks](#9-known-risks)
10. [Roadmap](#10-roadmap)
11. [Success](#11-success)
12. [Related tools](#12-related-tools)
13. [Open questions](#13-open-questions)

## 1. The problem

Git worktrees isolate code only. Ports, databases, env files, containers and
build caches still belong to the machine, so two worktrees of one project
fight over them. Two agents running the same test suite at the same time
write to the same database and bind the same port.

Coding agents make this common. A developer now runs several agents on one
repository at once, each in its own worktree, and each needs a complete
environment that the others cannot disturb.

wtctl gives every worktree that environment, for any stack, and keeps one
record of everything it has set up on the machine.

## 2. Users

**Primary: a developer running several coding agents on one repository, on
their own machine.** The agents work in worktrees that the agent harness
creates. The developer sets wtctl up once for the project, and from then on
each agent's worktree gets its environment without the developer doing
anything.

**The coding agent** is the most frequent caller of the CLI. It attaches an
environment, runs commands in it and gives it back. Every requirement on
output and error codes exists for this caller.

**Secondary:**

- A developer who works in several worktrees by hand.
- A team that commits the project config, so every member and every agent gets
  the same setup.

**Not targets for now:** agents that run in the cloud, and CI. wtctl is built
and tested for a developer's own machine. Nothing may prevent it from being
configured elsewhere, but no requirement covers that use.

## 3. Scope

wtctl manages what must differ between two worktrees of the same project:
databases, ports, environment variables, env files, containers and cache
directories.

Out of scope, in addition to the list in
[Purpose and scope](constitution/purpose-and-scope.md):

- **Agents that run inside a container.** Paths and addresses differ inside a
  container, so this needs its own design.
- **The sandboxes of coding agents.** What a sandbox lets a command do is up to
  the agent and its user. wtctl is a command like any other there.
- **Adopting existing resources.** wtctl never takes over a database or
  container it did not create, including the ones a developer already uses in
  the main checkout.
- **Moving data.** wtctl does not copy data into a new environment: not that of
  a developer, not a saved "golden" copy of a database, and not that of a
  message broker or a cache. What a new environment needs differs from project
  to project, so the project's hooks do it. The documentation shows how.
- **Usage reporting.** wtctl sends nothing to anyone (see section 8).

## 4. How wtctl is used

### Setting up a project

1. The developer runs `wtctl init`. It writes a starter project config, with
   the ID of the project. From phase 2, it also creates a folder for each hook
   in `.wtctl/hooks`. It also adds a short instruction for coding agents to
   `AGENTS.md`.
2. The developer edits the config: which resources the project needs, and which
   variables the app reads. From phase 2, they also put the scripts that fill a
   new environment into the folders of the hooks.
3. The developer changes the app's own configuration to read those variables
   and nothing else. No port, database name or password stays hard-coded.
4. The developer stores any values only they have, such as a third-party API
   key, in the vault.
5. The developer runs `wtctl attach` in the main checkout. The main checkout
   gets its own environment, with new resources.
6. The config, the hooks and the instruction are committed. A teammate who
   clones the repository runs step 4 and step 5 only.

Each developer also runs `wtctl skill install` once on a machine. It teaches
the coding agents there to use wtctl, in every project.

### An agent starts work

1. The harness creates a worktree and the agent starts in it.
2. The agent, following the skill, runs `wtctl attach`. A harness setup hook
   can run it instead.
3. wtctl gives the worktree an environment: its own databases, ports and
   variables, with caches copied from the main checkout. From phase 2,
   the project's hooks migrate and seed the databases.
4. The agent runs everything through `wtctl exec`, which supplies the
   environment's variables. Two agents can run the same test suite at the
   same moment.
5. When the user says the task is finished, the agent runs
   `wtctl detach --yes`. If the agent never does, and the worktree is deleted,
   `wtctl status --all` shows that the environment has no worktree, and
   `wtctl cleanup` removes it.

### Working in a monorepo

A repository with several apps declares one namespace per app. A worktree's
environment holds every namespace by default. From phase 2, a worktree can
take only the namespaces it is changing, and the rest point at the copies
running in the main checkout.

### Reusing worktrees

From phase 2, a developer or an agent who needs a worktree runs `wtctl lease`.
It hands out a free worktree from the pool, and creates one when none is free. A
pooled worktree keeps its installed dependencies and build caches. It goes back
with `wtctl detach`, and every lease gets a new environment.

A worktree that another tool created is not leased. It gets its environment with
`wtctl attach`.

## 5. Concepts

| Term | Meaning |
| --- | --- |
| Project | What one project config describes, identified by the project ID in it. Every worktree, clone or copy whose config holds that ID belongs to the project. |
| Base branch | The branch that new work starts from, named in the project config. |
| Environment | Everything wtctl sets up for one worktree: its resources, ports and variables. A worktree has at most one. |
| Resource | Something that an environment owns and that an adapter creates and removes, such as a database or a container. A port is a generated value, and a cache directory is a copied folder. |
| Adapter | A built-in module that creates, renews and removes one kind of resource. |
| Namespace | A named group of resources and variables inside an environment, usually one per app in the repository. |
| Generator | What makes up the value of a variable for an environment, such as a port. The server keeps the value. |
| Pool | The set of worktrees that `wtctl lease` created. They are kept and reused, so dependencies and build caches stay warm. |
| Lease | The use of a pooled worktree. It lasts as long as the worktree has an environment. |
| Hook | What a project has wtctl run before or after a lifecycle point. It is a folder in `.wtctl/hooks` with the name of that moment, such as `after-create`. |
| Step | One executable file of a hook, such as `10-migrate.sh`. |
| Project config | The committed file, or files, that declare namespaces, resources and variables. |
| Server | wtctl running in the background. It keeps the registry and the vault, and does unattended work. |
| Registry | The server's record of every project, worktree, environment, resource, and port. |
| Vault | The server's store of secret values: the credentials wtctl generates, and the values a developer supplies. |

### Lifecycle points

An environment moves through two points. Hooks can run before and after each:
`before-create`, `after-create`, `before-destroy` and `after-destroy`.

| Point | What happens |
| --- | --- |
| Create | The environment is set up for the first time, or a resource of it is created or rebuilt later. |
| Destroy | The environment is removed for good. |

`attach` and `lease` create an environment, and `detach` destroys it. This is the
same for a pooled worktree and for any other.

### Environment states

| State | Meaning |
| --- | --- |
| Ready | The environment can be used. |
| Suspended | Containers are stopped, because somebody asked for it. Data and port numbers are kept. |
| Released | Resources have been removed after a long idle period. The record is kept, and `attach` sets the environment up again. |

A command that is setting an environment up, or that stopped part-way, is no
state of the environment. Each resource is either ready or unfinished, and
the next `wtctl attach` finishes those that are not ready.

"Release" has only this meaning in wtctl. Giving an environment back is
`detach`, also for a pooled worktree.

## 6. Architecture

wtctl is one binary that runs as the CLI or as the server.

**The CLI does everything a person or an agent asks for.** It creates
worktrees, runs adapters and hooks, and writes files. It does this in the
caller's own shell, so tools resolve exactly as they do when the caller runs
them by hand: the same `PATH`, the same toolchain versions.

**The server holds what must be central, and does unattended work.**

- It keeps the registry and the vault, and is the only process that writes
  them.
- It allocates what must be unique across the machine, such as ports and
  environment IDs, and makes and keeps the other generated values.
- It holds nothing between requests. Each request from the CLI is one atomic
  change or one read, and is safe to repeat.
- It records the path of a worktree only as its last known path, to show it
  to people. Folders are moved, copied and deleted without the server
  knowing, so it never uses the path to find a worktree or to decide
  anything.
- It runs the jobs nobody is present for: releasing environments and
  reclaiming leases held by dead sessions, if these are built.

**The server takes away but never creates.** It never creates a worktree, a
database or any other resource, never starts a container, and never copies
data. Those are always done by the CLI, at the request of a person or an
agent.

**Adapters know one kind of resource each.** An adapter calls that tool's own
command-line program, returns values, and never calls another adapter. The
core of wtctl decides order, state and cleanup. Both the CLI and the server
use the same adapters.

**The CLI is the only public interface.** The protocol between the CLI and
the server is private and can change in any release. Hooks, scripts and
agents call the CLI.

## 7. Requirements

Each requirement has an ID and the phase that delivers it (see
[Roadmap](#10-roadmap)). Command and flag names in this section show intent
and may change until 1.0.

### Server and registry

- **SRV-1** (phase 1). One binary runs as the CLI or as the server.
  `wtctl server` runs the server in the foreground. `wtctl server start`,
  `stop` and `restart` manage a detached server, and `wtctl server status`
  reports on it.
- **SRV-2** (phase 1). If no server is running, a command that needs one
  fails and says how to start it. The CLI never starts a server on its own.
- **SRV-3** (phase 1). There is one server per user account. It listens on a
  Unix socket that only its owner can use, checks the caller's user ID on
  each connection, and opens no network port.
- **SRV-4** (phase 1). The registry covers every project of that user, so
  ports and names are unique across projects.
- **SRV-5** (phase 1). Only the server writes the registry and the vault. The
  CLI changes them by asking the server.
- **SRV-6** (phase 1). The CLI records each resource in the registry before
  it creates it, so a resource left behind by a crash can always be found.
- **SRV-7** (phase 1). Each request the CLI makes to the server is one atomic
  change or one read, and is safe to repeat. The server holds no locks and
  nothing else between requests, so commands in different worktrees never
  wait for each other.
- **SRV-8** (phase 1). If the CLI stops part-way through a change, nothing
  has to react. What it created is already recorded (see SRV-6), and running
  the command again resumes the work.
- **SRV-9** (phase 1). Registry state survives a crash or a restart of the
  server.
- **SRV-10** (phase 1). Every request carries the version of the CLI that
  sent it. When it differs from the server's version, the command fails and
  says to restart the server. `wtctl server stop`, `restart` and `status`
  work across versions. Installing a new version stops a running server.
- **SRV-11** (phase 1). The server does not remove the environment of a
  deleted worktree on its own, because it cannot tell a deleted worktree from
  one that was moved. `wtctl status --all` shows environments without a
  worktree, and a person removes them with `wtctl cleanup`.
- **SRV-12** (phase 4). For unattended work, the server uses the shell
  environment that the CLI recorded when the environment was last attached,
  so the same tools are found.
- **SRV-13** (phase 4). The server never runs a project's hooks. An environment
  with destroy hooks is therefore never removed on its own. A removal that
  fails is not tried again. How a person learns what was left behind is settled
  in phase 4.
- **SRV-14** (phase 1). `wtctl server auto-start on` registers the server to
  start at login, as a launchd agent on macOS or a systemd user service on
  Linux, and `wtctl server auto-start off` removes the registration. Without
  it, the server is started by hand with `wtctl server start`.
- **SRV-15** (phase 1). Once a day, the server looks for a newer release, and
  `wtctl status` tells of it. The user can turn this off. It sends nothing about
  the user, the machine or their projects.

### Worktrees and environments

- **ENV-1** (phase 1). `wtctl attach` gives an existing worktree an
  environment, without moving or recreating the worktree. The worktree can
  come from any tool: an agent harness, another worktree manager, or plain
  git.
- **ENV-3** (phase 1). A worktree has at most one environment.
- **ENV-4** (phase 1). `wtctl detach` removes an environment's resources. It
  never removes a worktree that wtctl did not create.
- **ENV-6** (phase 1). Worktrees attach in any order. The main checkout does
  not have to be attached first. A feature that needs the environment of the
  main checkout checks for it itself.
- **ENV-7** (phase 1). The main checkout's environment gets new resources.
  wtctl never adopts or changes what the developer had before.
- **ENV-8** (phase 1). The main checkout's environment is never released or
  removed automatically. A person or an agent removes it with `wtctl detach`,
  as in any other worktree.
- **ENV-9** (phase 1). Each environment has a stable ID that the server
  issues. The CLI keeps the ID in the worktree and sends it with every later
  request. Resource names are built from the project and that ID, not from
  the branch, so they do not change when a worktree changes branch.
- **ENV-10** (phase 1). Running `wtctl attach` again brings an environment in
  line with its config: it adds what is new and updates the variables. It
  also removes a resource that the config no longer lists, and creates one
  whose settings changed from scratch, without its data. A database whose server
  is such a resource goes with it. It needs no flag for this, and says which
  resources it removed or rebuilt, and why.
- **ENV-11** (phase 1). The data in an environment is disposable. `detach`
  and `cleanup` still list what they will remove, and ask before they do,
  unless `--yes` is given.
- **ENV-12** (phase 1). wtctl never prompts when no terminal is attached. A
  command that needs confirmation fails and names the flag to pass.
- **ENV-13** (phase 1). To start afresh, a developer runs `wtctl detach` and
  then `wtctl attach`. The worktree gets a new environment, with new
  resources.
- **ENV-14** (phase 2). The project config can set where `wtctl lease` creates
  worktrees. Without the setting, they are in `.wtctl/local/worktrees` in the
  main checkout.
- **ENV-15** (phase 2). What wtctl keeps in a worktree is in `.wtctl/local`, and
  git ignores it without a change to any file of the project. Everything else in
  `.wtctl` belongs to the project and is committed, such as its hooks. wtctl
  never changes or removes it.

### Project config

- **CFG-1** (phase 1). The committed config declares a project's namespaces,
  resources, variables, variants, env files, files to copy and cache
  directories. It does not declare hooks (see HK-3). Files to copy can also be
  listed in `.worktreeinclude` (see CAC-5). The config is one file at the root, or
  is split as CFG-3 says. A file can be TOML (`wtctl.toml`) or YAML (`wtctl.yaml`
  or `wtctl.yml`), with one schema for both.
- **CFG-2** (phase 1). A flag of `attach` can point a worktree at another
  config file, such as the one it has checked out. wtctl records that choice,
  so later commands in the worktree need no flag.
- **CFG-3** (phase 1). The developer chooses between two forms, which are not
  mixed. The root file declares every namespace, or each config file declares
  the one in its own folder, and the root file lists the other folders.
- **CFG-4** (phase 1). If more than one config file exists in a folder, wtctl
  stops with an error.
- **CFG-5** (phase 1). One config is in force for the whole project: the one
  committed on the base branch. It does not change with the branch that a
  worktree has checked out. Until the base branch has a config, a worktree
  uses its own.
- **CFG-6** (phase 1). The committed config holds no secrets. Secret values
  live in the vault.
- **CFG-7** (phase 1). `wtctl validate` reports errors with file, line and
  key, before anything is created.
- **CFG-8** (phase 1). wtctl has a JSON Schema for the structure of the config,
  in both formats and both forms. It describes every setting, with an example, so
  that an agent can write a config from it. `wtctl schema` prints the one that
  belongs to the installed version, and it is published for editors, which can
  validate and autocomplete with it. What a schema cannot express, such as a
  folder that does not exist or references in a circle, stays with
  `wtctl validate`. The two never disagree about the structure.
- **CFG-9** (phase 1). `wtctl init` writes a commented starter config, with a
  new project ID and the base branch. From phase 2, it also creates a folder for
  each hook, with a file that explains it. It also adds the instruction for
  coding agents (AGT-8), in a project that has a config too.
- **CFG-10** (phase 4). Settings that belong to the machine, such as the
  pool's maximum size, come from the user's own settings and never from a
  branch. They are in `settings.yaml`, in `$XDG_CONFIG_HOME/wtctl` or
  `~/.config/wtctl`, and wtctl only reads them.

### Namespaces

- **NS-1** (phase 1). A namespace is a named group of resources and
  variables. Every variable belongs to a namespace, also in a project with a
  single app, and is scoped to it, so two namespaces can each have a
  `DATABASE_URL`.
- **NS-3** (phase 1). One namespace can refer to another's values, so one app
  can be given the address of another.
- **NS-4** (phase 1). Every namespace has a folder, and the one whose folder is
  the root of the repository is the root namespace. Commands work on it unless
  a flag selects another namespace by name. In the folder of another namespace,
  they fail without the flag, so that nobody gets the wrong variables unnoticed.
- **NS-5** (phase 1). An environment holds every namespace in the config.
- **NS-6** (phase 2). `wtctl attach` can take only chosen namespaces. The
  variables of the others resolve to the main checkout's environment.
- **NS-7** (phase 2). The choice can change later. Running `attach` again
  with another namespace added gives the worktree its own copy, and the
  variables switch to it.

### Variables

- **VAR-1** (phase 1). Environment variables are the one channel between
  wtctl and the app. wtctl resolves the whole set for each environment from
  generated values such as ports, adapter outputs, vault values, variables of
  the caller's shell, and templates in the config.
- **VAR-2** (phase 1). `wtctl exec` runs a command with the variables,
  `wtctl shell` opens a shell that has them, and `wtctl env` prints them.
- **VAR-3** (phase 1). wtctl writes an env file only where the config asks
  for one, for tools that read files. It holds what `wtctl exec` gives a
  program. `wtctl attach` and `wtctl rotate` write it.
- **VAR-4** (phase 1). wtctl replaces the whole env file, whatever is in it and
  whoever wrote it. It warns when git tracks the file or does not ignore it.
- **VAR-5** (phase 1). The server allocates ports that are unique across all
  of the user's projects, records them, and frees them when the environment
  is removed. A suspended environment keeps its port numbers.
- **VAR-6** (phase 1). The config can give a port a preferred number. The
  main checkout's environment gets that number when it is free.
- **VAR-7** (phase 1). wtctl builds unique names for each environment, such
  as database names and Compose project names.
- **VAR-8** (phase 1). A value that is the same in every environment is
  declared once: in the config if it is not secret, in the vault if it is.
- **VAR-9** (phase 2). `wtctl check` flags two environments that resolve to
  the same value, such as a hard-coded port.
- **VAR-10** (phase 1). A variable in the config can refer to other variables,
  also in another namespace, to the ID of the environment, to variables of the
  caller's shell, to values of the vault and to the outputs of resources, such
  as the address of a database. References can be as deep as the developer
  likes. A circle is an error. A variable of the shell, a value of the vault or
  a resource that is missing causes a warning, and what depends on it is not
  set. When a resource needs a value of the shell or the vault that is missing,
  `wtctl attach` fails before it creates anything.
- **VAR-11** (phase 1). A namespace can have variants, such as one for tests,
  that give other values to the same variables. A flag of `wtctl env`,
  `wtctl exec` and `wtctl shell` chooses one, and a variant can have env files
  of its own.

### Generators

- **GEN-1** (phase 1). The value of a variable can come from a generator, and so
  can a value that a resource needs, such as a password. The server makes it once
  for each environment, and keeps it until it is rotated, its generator is
  changed in the config, or the resource or the environment is removed.
- **GEN-2** (phase 1). The CLI tells the server which values the config asks
  for, and the server makes those that are missing and replaces those whose
  generator was changed. So after a change to the config, it is enough to start
  a program again. A value that a resource uses is replaced only by
  `wtctl attach` and `wtctl rotate`, which give the resource the new one. A value
  the config no longer asks for is kept until it is rotated or the environment is
  removed.
- **GEN-3** (phase 1). Ports come from fixed ranges that are built into the
  server. The config can name a range as a hint, and cannot change one.
- **GEN-4** (phase 1). `wtctl rotate` replaces one generated value or all of a
  namespace, and with `--all` those of the whole environment. The values of the
  resources there are among them, and every resource that uses a replaced value
  gets the new one and keeps its data. It removes those that the config no longer
  asks for, unless a resource still uses them.
- **GEN-5** (phase 1). A generator can make random text. A generated value is
  secret only if the config says so. It is then kept in the vault.

### Vault

- **VLT-1** (phase 1). The vault holds the credentials wtctl generates for
  resources, such as each environment's database password, and the generated
  values that the config marks as secret.
- **VLT-2** (phase 1). A developer stores a value of their own in the vault
  with a command, once per project. The config refers to it by name, and every
  environment of that project receives it. A value that is missing causes a
  warning that names the command. When a resource needs it, `wtctl attach`
  fails instead, and names the command too.
- **VLT-3** (phase 1). Vault values stay on the machine and can be read only
  by the user who owns them.
- **VLT-4** (phase 1). Vault values are encrypted at rest, in the same store
  as the registry. The key is a file that only the user can read. The server
  creates it when there is none. A value whose key was lost counts as missing.
- **VLT-5** (phase 1). A developer can store another value for one
  environment. It takes the place of the project's value there, and is removed
  with the environment.

### Adapters and resources

- **RES-1** (phase 1). Adapters are built in and live in wtctl's repository.
  Supporting a new kind of resource means adding an adapter, not changing the
  core.
- **RES-2** (phase 1). Every adapter offers the same operations: check whether
  a resource can be created, create it, give it new values, and remove it. All
  of these can be repeated, and finish what was cut short. From phase 3, an
  adapter can also start a resource that has stopped, which keeps the data.
  `wtctl attach` does this for every resource that is ready. From phase 4, an
  adapter can also stop a resource and start it again as it was, for
  environments that are suspended.
- **RES-3** (phase 1). wtctl, and not the adapter, records what an environment
  owns and decides what happens to it. When the settings of a resource change,
  it is removed and created.
- **RES-4** (phase 1). An adapter calls the tool's own command-line program,
  such as `psql` or `docker`. A client library is linked only where the
  command-line program cannot do the job.
- **RES-5** (phase 1). An adapter checks that the program it needs is
  installed, and names the missing one if not.
- **RES-6** (phase 1). An environment can hold several resources of the same
  kind, such as a development database and a test database.
- **RES-7** (phase 1). The developer declares in the config where a service
  runs. How environments are isolated on it is declared only where an adapter
  offers a choice. Postgres offers none.
- **RES-10** (phase 1). A resource starts empty. From phase 2, the project's
  hooks fill it (see HK-2).

### Postgres

Postgres is the first adapter, because it exercises create, renew and remove.

- **PG-1** (phase 1). The adapter works against a Postgres server at an
  address the developer configures. The server can run natively or in a
  container the developer already runs. wtctl starts nothing.
- **PG-2** (phase 1). Each `postgres` resource of an environment is a database
  of its own on that server, with a role of its own that owns it.
- **PG-3** (phase 1). To administer the server, the adapter uses the
  connection `psql` would use in the caller's shell, unless the config and
  the vault say otherwise.
- **PG-5** (phase 3). An environment can have a Postgres server of its own,
  which Docker Compose runs.

### Docker and Compose

- **DKR-1** (phase 3). For a service in Docker Compose, each environment gets
  its own copy of the Compose project, with its own project name, host ports
  and volumes. Only the ports that the config names are published.
- **DKR-2** (phase 3). wtctl does this without editing the developer's
  Compose file.
- **DKR-5** (phase 3). Containers are started and stopped by the CLI. The server
  never starts them.

### Caches and files

- **CAC-1** (phase 1). Each worktree gets its own copy of the dependency and
  build directories that the project lists, taken from the main checkout. Each
  namespace can list its own, with the syntax of `.gitignore`.
- **CAC-2** (phase 1). wtctl uses copy-on-write cloning where the filesystem
  supports it, and a plain copy where it does not.
- **CAC-3** (phase 1). wtctl does not link worktrees to one shared directory
  by default, because one worktree installing a package would change it for
  all.
- **CAC-4** (phase 1). wtctl copies the local files that the project lists from
  the main checkout in the same way, such as `.env`. It copies only what git
  ignores, and keeps whatever the worktree already has.
- **CAC-5** (phase 1). wtctl also copies what `.worktreeinclude` lists, the file
  that other worktree tools read. It is added to the lists in the config, so a
  project can use either or both.

### Hooks

Hooks are how a project does what only it can know, such as migrating and
seeding a database, or restoring a saved copy of one. wtctl calls them at the
right time, gives them what they need, and is clear about failures. The rest is
up to the scripts.

- **HK-1** (phase 2). There are four hooks: `before-create`, `after-create`,
  `before-destroy` and `after-destroy`.
- **HK-2** (phase 2). `attach` and `lease` run the create hooks of a namespace
  when its environment is new, and when a resource of the namespace is created or
  rebuilt. The hooks stay due until they have succeeded. `detach` runs the destroy
  hooks. A project's hooks need no change when it starts using the pool.
- **HK-3** (phase 2). A hook is a folder, `.wtctl/hooks/<hook>`, that is
  committed in the folder of its namespace. The executable files in it whose names
  start with two digits and a hyphen are its steps. They run one at a time, in the
  order of their names. Every worktree runs those of its own branch.
- **HK-4** (phase 2). Hooks run automatically, with no approval prompt.
- **HK-5** (phase 2). A step runs as `wtctl exec` would run it, in the folder of
  its namespace: with the variables of the namespace, the paths of the worktree and
  of the main checkout, the branch, and the ID of the environment. `after-create` also
  gets the names of the resources that are new. At `after-destroy`, the environment
  is gone, so its steps do not get the variables of the namespace. A step
  cannot return values to wtctl.
- **HK-6** (phase 2). wtctl does not track what a hook does. Undoing it
  belongs in a destroy hook.
- **HK-7** (phase 2). A step that fails stops the hook and the command. When a
  create hook fails, `attach` keeps the environment, and the next `attach` starts the
  hooks again from the first step. When `before-destroy` fails, `detach` removes nothing.
  When `after-destroy` fails, there is only a warning, because the environment is gone.
- **HK-8** (phase 2). One flag, `--no-hooks`, disables all hooks for a single run.
- **HK-9** (phase 2). Every step has to be safe to run twice. This means that the
  second run succeeds, and that it does not destroy data that somebody has worked
  with. wtctl cannot check it. So the README and the agent skill state the rule with
  its reason and with examples, and the error of a failed create hook says that the next
  `attach` starts from the first step.
- **HK-10** (phase 2). A mistake in the folder of a hook is an error, and never a step
  that silently does not run: a step that is not executable, a number that is not of
  two digits, or an unknown hook. `wtctl validate` finds these, and lists the
  steps.

### Pool

- **POOL-1** (phase 2). The pool holds the worktrees that `wtctl lease` created,
  and no others. There is no other command to create a worktree, and the server
  never adds one. A worktree from another tool gets its environment with
  `wtctl attach`.
- **POOL-2** (phase 2). `wtctl lease` hands a free pooled worktree to a
  session and switches it to the requested branch. Its dependencies and build
  caches are kept.
- **POOL-3** (phase 2). If no pooled worktree is free, `lease` creates a new
  one and adds it to the pool. From phase 4, the user's settings can hold a
  maximum. At the maximum it fails and says so.
- **POOL-4** (phase 2). `wtctl detach` gives a worktree back. It removes the
  environment and lets go of the branch. The next lease gets a new environment.
- **POOL-6** (phase 4). If a session ends without giving its worktree back, the
  server reclaims the lease.
- **POOL-7** (phase 2). The server never removes a pooled worktree or its
  environment. Only a person does. If a pooled worktree's folder disappears,
  `wtctl status` flags it.
- **POOL-8** (phase 2). A pooled worktree with uncommitted changes, or with
  commits that are on no branch, is never reused. `wtctl status` flags it, and a
  person decides what to do with the work. Commits on a branch stay in the
  repository, also when they are not pushed, so they do not keep a worktree out
  of the pool.

### Idle environments

- **IDL-4** (phase 4). A person can suspend an environment. Its containers stop,
  and its data and port numbers stay. `attach`, `exec`, `shell` and `rotate`
  resume it. The server never suspends one on its own, because nothing tells
  reliably whether somebody still needs it.
- **IDL-5** (phase 4). After a longer idle period measured in days, the
  server releases an environment. Its resources are removed, the worktree
  keeps its record, and `wtctl attach` sets it up again.
- **IDL-6** (phase 4). The main checkout's environment and pooled
  environments are never released.
- **IDL-7** (phase 4). The server never deletes a worktree. After a release,
  `wtctl status` lists the worktree as stale.
- **IDL-8** (phase 4). Every state change is recorded and shown by
  `wtctl status`.

### CLI

- **CLI-1** (phase 1). Every command can print machine-readable output.
- **CLI-2** (phase 1). Every JSON output carries a schema version, and every
  failure has a documented error code.
- **CLI-3** (phase 1). `wtctl status` shows the current worktree with its
  environment, state and ports. `wtctl status --all` shows every worktree of
  the project, and anything waiting for a person. Apart from `wtctl server`,
  no command shows anything of another project.
- **CLI-4** (phase 1). `wtctl cleanup` removes what deleted worktrees and
  crashed sessions left behind. It removes only what a person names, by ID,
  and works in any folder, also outside a repository. It runs no hooks, because
  the worktree a hook would run in is gone. A resource that `cleanup` or
  `detach` cannot remove is named in a warning, and is not tried again.
- **CLI-5** (phase 1). Agents use a small set of commands: `status`,
  `attach`, `detach`, `env`, `exec`, `rotate`, `schema` and `validate`.
- **CLI-6** (phase 2). `lease` joins the agent commands.
- **CLI-7** (phase 4). `wtctl suspend` suspends the environment of the current
  worktree, of the worktree with a given branch, or of all other worktrees.
  `wtctl status --all` shows when each was last used.

### Website

- **WEB-1** (phase 1). The home page of wtctl.dev says what wtctl does, for whom,
  and how to install it on each platform.
- **WEB-2** (phase 1). The site counts visits with Cloudflare Web Analytics, and
  collects nothing else about its visitors. It sets no cookies, and loads nothing
  else from another host.
- **WEB-3** (phase 1). The docs lead a new user from installing wtctl to two
  worktrees that run side by side. They describe every command and every setting,
  and state each known risk.
- **WEB-4** (phase 1). The docs have a guide for each kind of resource, and for env
  files, tests, several apps in one repository, hooks, leasing and coding agents.

### Agents

- **AGT-1** (phase 1). wtctl carries an agent skill in the standard
  `SKILL.md` format. A subcommand installs it in the home folder, for each
  coding agent that the developer chooses, and removes it. The skill belongs
  to the machine, as wtctl does, and is not committed.
- **AGT-2** (phase 1). The skill tells the agent to check that its worktree
  has an environment, to attach one before running anything, to run commands
  through wtctl, and to give the environment back with `wtctl detach --yes`
  when the user says the task is finished. When a command asks for it, the
  agent also starts or restarts the server. To change the config, the skill
  tells the agent to read `wtctl schema` and to run `wtctl validate`
  afterwards.
- **AGT-4** (phase 1). When the server starts, it brings every installed copy
  of the skill up to date, so that the skill matches wtctl after an upgrade.
- **AGT-5** (phase 1). For harnesses with a worktree setup hook, the
  documentation gives a one-line snippet that runs `wtctl attach`.
- **AGT-7** (phase 2). The skill teaches the agent to write hooks: when each one
  runs, what it gets, which one to use for what, and that every step has to be safe to
  run twice (see HK-9).
- **AGT-8** (phase 1). `wtctl init` adds a short instruction to the files that
  coding agents read in every session, so that an agent without the skill
  attaches its worktree too. It changes nothing else in them.
- **AGT-9** (phase 1). The skill tells the agent to mention a newer version to
  the user, and not to upgrade on its own.

## 8. Qualities

The guarantees every design must keep are in
[Product principles](constitution/product-principles.md). This section adds
what is specific to the requirements above.

### Platforms

- Linux and macOS are supported and tested from the first release.
- WSL2 is supported as Linux.
- Native Windows has no phase yet. No design may rule it out, and a design
  must name any Unix-only facility it depends on.
- Copy-on-write cloning needs a filesystem that supports it. The macOS
  default does. On Linux, XFS and Btrfs do, but the common default, ext4,
  does not, so the plain copy must work well.
- On macOS, Docker runs inside a virtual machine. Containers cost more there,
  and cloning on the host cannot reach data inside container volumes.

### Installing

- wtctl ships as a single binary with no runtime to install.
- The first release offers prebuilt binaries for Linux and macOS, and an
  install script that downloads the right one. Other channels come later.
- On an upgrade, the install script stops a running server before it
  replaces the binary. It changes nothing when the newest version is installed.

### Speed

- Setting up an environment needs no full dependency install when a warm
  cache exists.
- Numeric targets are set once each phase can be measured.

### Compatibility

- While wtctl is on `0.x`, the JSON output and error codes can change. The
  release notes list every breaking change and any manual step it needs.
- From 1.0, the JSON output and error codes of the agent commands stay
  backward compatible.
- 1.0 is not tied to a phase. The maintainer declares it when wtctl is stable
  enough.

### Privacy

- wtctl collects and sends no usage data. The only request that it makes on its
  own asks GitHub for the newest version (SRV-15).
- If usage reporting is ever added, nothing is sent before the user has
  explicitly agreed.

## 9. Known risks

The documentation must state each of these plainly.

- **Some caches do not survive copying.** A cache that holds absolute paths,
  such as Python's `.venv`, still points at the main checkout. The project
  should not list it, and should create it in each worktree instead.
- **A full copy can be large.** Without copy-on-write, such as on ext4, every
  worktree has all of a listed cache on the disk.
- **Hooks run automatically.** Hooks run with the user's permissions and no
  prompt. Running wtctl in an unfamiliar repository runs its scripts. An
  agent that edits a hook can run code outside its own restrictions, and the
  server runs destroy hooks with nobody watching.
- **Hooks run more than once.** After a failure, the next `wtctl attach` starts the
  create hooks again from the first step, and a rebuilt database runs all of those of its
  namespace. A step that is not safe to run twice then fails, or destroys data.
- **What a hook made can stay behind.** `wtctl cleanup` runs no hooks, because
  the worktree is gone. It removes what wtctl created, and not what a hook created
  elsewhere, such as a storage bucket.
- **Secrets are not hidden from agents.** wtctl keeps secrets out of git,
  apart between environments, and away from other users. It does not hide an
  environment's secrets from the agent working in it, or from any process
  running as the same user.
- **An env file is replaced as a whole.** The first `wtctl attach` after a
  project names a `.env` in its config replaces the one that a developer wrote,
  in every checkout, and git has no copy of it. Keys that are still needed go
  into the config or the vault first.
- **An env file holds secrets in plain text.** Only the user can read it, but it
  stays in the worktree after `wtctl detach`, and can be committed when git does
  not ignore it.
- **A shared namespace shares data.** A worktree that shares a namespace with
  the main checkout writes into the main checkout's data.
- **The role of a database is a superuser.** Frameworks have to create databases
  and install extensions with it. An app can therefore change and delete every
  database on its Postgres server, also those of other worktrees.

wtctl's handling of secrets is for local development only.

## 10. Roadmap

The order is planned and may change. The numbers name the phases and are not the
order of the work, which is under
[The order of the work](#the-order-of-the-work).

| Phase | What it delivers |
| --- | --- |
| 1. Core | The server with its registry and encrypted vault, starting the server at login, attaching environments to worktrees, the main checkout's environment, the project config with namespaces, variables and their delivery, ports and names, cache and file copying, the CLI, the agent skill, and the Postgres adapter on an existing server. |
| 2. Leasing, hooks and namespace subsets | Pooled worktrees with `wtctl lease`. Hooks. Attaching only some namespaces. `wtctl check`. |
| 3. Docker Compose | A Compose project per environment, and a Postgres server per environment. |
| 4. Saving resources | Suspending environments on request, the user's own settings, and harness worktree hooks. Perhaps releasing environments and reclaiming leases. |

More adapters are added after phase 1 as demand shows, not as a phase of
their own.

### The order of the work

1. Phase 3, Docker Compose. It is built, apart from PG-5.
2. Hooks, from phase 2. They are built.
3. Phase 4, up to the user's own settings. See
   [Phase 4 in detail](#phase-4-in-detail).
4. What is left of phase 1: the website, the test of two agents with the example
   apps, macOS, and the first release.
5. The rest of phase 2: `wtctl check`, then attaching only some namespaces.

The place of the rest of phase 4 among the others is not decided.

### Phase 1 in detail

- A new environment's databases start empty. In a project without hooks, the
  developer or the agent migrates and seeds them with `wtctl exec` after
  `attach`.
- The only unattended job of the server is to look for a newer release.
- Phase 1 is checked with small apps in Django, in Phoenix with Ecto, and in
  Express with Prisma. A test runs each of them in two worktrees at once. The
  first two use a Postgres server that already runs, and the last one gets its
  server from Docker Compose. Another test does the same with a monorepo of the
  apps in Django and Express, which share a server from Docker Compose.
- **Phase 1 is done when** two agents, each in its own worktree, run the same
  example app's tests at the same time without clashing, on both macOS and
  Linux. The test passes with Claude Code and with Codex.

### Phase 2 in detail

- Leasing and hooks are built. The rest comes after the first release.
- The create hooks migrate and seed the databases of a leased worktree in every
  lease, as after `attach`.
- A lease ends only with `wtctl detach`. Whether the server ever reclaims one is an
  open question.

### Phase 4 in detail

These OpenSpec changes are planned:

| # | Change | What it delivers | Depends on |
| --- | --- | --- | --- |
| 1 | `add-suspend` | `wtctl suspend`, which stops the containers of environments. `attach`, `exec`, `shell` and `rotate` start them again (IDL-4, IDL-8, CLI-7). | None |
| 2 | `add-user-settings` | The user's own settings, with the maximum size of the pool (CFG-10, POOL-3). | None |

The server was also to suspend idle environments. This was dropped, because nothing
tells reliably whether an environment is idle: a dev server that is needed looks like
one that was forgotten, and an app can keep its connections to a database open for as
long as it runs. Releasing environments (IDL-5 to IDL-7, SRV-12, SRV-13) and reclaiming
leases (POOL-6) were to rely on the same, and are not planned until there is an answer.

How the work goes:

1. The proposals of changes 1 and 2 are written together on one branch.
2. The maintainer goes through them one by one. A decision that affects another
   proposal is carried into that one too.
3. Once they are approved, they are committed on their own.
4. They are implemented one at a time, in this order, with a review after each.

The questions to settle first are under [Open questions](#13-open-questions).

### Direction, not yet committed

These are intended, and have no requirements yet. Each gets them when its
turn comes.

- Local hostnames with HTTPS for each worktree, through a reverse proxy.
- Values read from external secret managers.
- Resources that cannot be isolated, such as a third-party sandbox account,
  handed out to one environment at a time.
- A single container outside Compose (DKR-3). A short Compose file does the
  same.
- Containers that run once and are shared by every environment.
- Native Windows.
- A setup command that inspects the repository and proposes a config.
- Worktrees from the pool for harnesses that let a tool supply them, such as
  through Claude Code's worktree hooks (POOL-10). Today that serves a single
  agent, which does not give back the worktrees of its subagents.
- More ways to install, such as Homebrew.

## 11. Success

wtctl is built to be used as widely as possible. The program sends no usage data,
so success is judged from other numbers:

- downloads of releases;
- stars on the repository;
- issues, discussions and pull requests opened by people outside the project;
- visits to wtctl.dev.

No numeric targets are set.

## 12. Related tools

Each of these covers part of the same problem. The descriptions come from
each project's own README or homepage, read in December 2026.

| Tool | What it does |
| --- | --- |
| [Worktrunk](https://github.com/max-sixty/worktrunk) | Manages worktrees for parallel agents, runs hooks, and shares build caches by copy-on-write. |
| [workz](https://github.com/rohansx/workz) | Sets up a worktree an agent created: syncs dependencies, gives it a port range, and can create a Postgres database and isolate a Compose project. |
| [Binky](https://github.com/andreisilva1/binky) | Gives each worktree ports, env values, URLs and a slice of a shared database server, through adapters and one daemon per machine. |
| [Treehouse](https://github.com/kunchenguid/treehouse) | Keeps a pool of worktrees and hands them out again, so dependencies stay warm. It runs no daemon. |
| [Coasts](https://coasts.dev/) | Runs a whole Docker Compose environment per worktree, with a background daemon. |

wtctl combines three things: environments attached to worktrees that any tool
created, built-in adapters behind one server that records everything on the
machine, and a pool of reusable worktrees.

## 13. Open questions

Each is settled in the OpenSpec change named, not before.

| Question | Settled in |
| --- | --- |
| How are release binaries built and published? | Phase 1 |
| How does a namespace isolate a service such as a cache or a broker: its own instance, or a name prefix on a shared one? | The adapter's own change |
| Does the server ever release an environment (IDL-5) or reclaim a lease (POOL-6)? Nothing tells reliably whether somebody still needs one. The end of a session, which a harness can report, is a clearer sign than a guess. | Before `add-release` and `add-lease-reclaim` are planned |
| May the server delete data without being asked (IDL-5)? The constitution wants a confirmation or an explicit flag. Proposed: only once the user has set a period for it in their settings, and the constitution says so. | `add-release` |
| POOL-6 has the server reclaim a lease, while POOL-7 and IDL-6 say that it never removes the environment of a pooled worktree. Which one holds? | `add-lease-reclaim` |
