# Resources and adapters: design

This is the working design for how wtctl creates and removes what an
environment owns, such as a database. It covers several OpenSpec changes, so
it is settled here first. Each change then takes its part into its own
proposal and design.

- [Product requirements](../prd.md) says what is wanted. Where this design
  needs one of them changed, it is listed under
  [Corrections to the requirements](#corrections-to-the-requirements).
- Setting names in the examples are illustrations. Each is settled in the
  change that adds it.

**Status:** the sections under [Agreed](#agreed) are settled. Those under
[Proposed](#proposed) follow from them, and have not been agreed one by one.

## Contents

1. [Agreed](#agreed)
2. [Proposed](#proposed)
3. [Corrections to the requirements](#corrections-to-the-requirements)
4. [The changes](#the-changes)

## Agreed

### Words

- A **resource** is what an environment owns, such as a database or a
  container. The config declares resources.
- An **adapter** is the code that looks after one kind of resource. One adapter
  can look after several resources of an environment.
- "Service" is used for neither. It usually means a running server, which
  several environments can share, and Compose and systemd have services of
  their own.

### Resources belong to a namespace

A resource belongs to the namespace that it is declared in, as a variable does:

- `resources` at the top level of the root config belong to the root namespace,
  and those of an included config to the namespace of that config.
- When the root config holds `namespaces`, each of them has its own `resources`,
  and there are none at the top level.

```yaml
namespaces:
  api:
    path: apps/api
    resources:
      dev: { kind: postgres }
    variables:
      DATABASE_URL: ${resource.dev.URL}
  worker:
    path: apps/worker
    variables:
      DATABASE_URL: ${api.resource.dev.URL}
```

- The namespace and the name together tell a resource from all others of an
  environment. Two namespaces can each have a `dev`.
- `${resource.dev.URL}` is a resource of the same namespace, and
  `${api.resource.dev.URL}` one of `api`. Two apps that share a database do it in
  this way: one declares it, and the other refers to it.
- `attach` creates the resources of every namespace.
- `rotate` replaces the values of resources by namespace, or all with `--all`.

### An adapter owns everything about its kind

An adapter knows its tool, its settings, how to check them, and its part of the
JSON Schema. The rest of wtctl talks to the interface and treats what is behind
it as opaque.

| Part | Knows | Does not know |
| --- | --- | --- |
| `wtctl-config` | A resource has a namespace, a name, a kind, and settings with line numbers | What the settings mean |
| `wtctl-registry` | The namespace, name, kind, record and state of a resource, and the hash of its settings | What is in the record |
| `orchestrator` | Order, state and resuming | Any tool |
| `wtctl-adapters` | Each adapter: its own tool | The server, the registry, the vault, other adapters |

```
   cli  -- builds the set of adapters, passes it in
    |
    v
 orchestrator ----> adapter interface <---- postgres
                                      <---- compose
```

- Adapters are built in. Loading adapters from outside wtctl is out of scope,
  as the constitution says.
- Each adapter is a private module of `wtctl-adapters`, so that no other code
  can name it. Only the interface and the set of adapters are public.
- The set is passed in, so that tests can use a fake adapter.
- Adding an adapter means adding its folder, and one line in the lookup.
- `wtctl-config` holds the JSON Schema for everything but the settings of each
  kind. `wtctl schema` puts in the part of each adapter.

Generators stay a typed enum. There are few of them, and they are small.

### Settings can refer to other values

The settings of a resource can refer to the vault, the shell, the ID of the
environment, variables, and the outputs of other resources. `attach` fills them
in before it creates the resource. Adapters never call each other.

Settings are texts, lists and maps, because some of them are nested.

- `validate` has no values. There, an adapter sees that a setting holds a
  reference, and checks everything else.
- A setting is secret when its adapter says so, such as a password, or when it
  holds a value that is secret. An output that holds a secret, such as an address
  with a password in it, is secret too.
- A value of the shell is stored with the resource, because `cleanup` can run in
  another shell. In a secret setting, it is stored encrypted, in the vault. The
  same goes for a password that is written in the config itself.

### One sorted graph

Variables and resources are in one graph, built from the references in the
config. The core builds it, and adapters take no part. It extends the one that
already sorts variables.

```
 PG_PASSWORD --> pg --> dev  --> DATABASE_URL
      |           |
      |           +---> test --> TEST_DATABASE_URL
      |                  ^
      +------------------+   (also to dev)
```

- Resources are created in this order, and removed in the reverse order.
- A circle is an error that `wtctl validate` reports, as for variables.
- A new value follows the same graph and the same order. It reaches another
  resource only when a value that it uses has changed, or, from phase 3 on, when
  that one lived inside something that was created again.

### Databases and the servers they are on

The kind `postgres` is a database on a server. It never starts or stops a
server, wherever that server runs. There are two cases:

- **The server already runs**, natively or in a container that the developer
  started. This is phase 1.
- **wtctl runs the server**, as a service of another resource of the kind
  `compose`. This is phase 3.

```yaml
namespace: root
variables:
  PG_PASSWORD: { generate: text, secret: true }
  DATABASE_URL: ${resource.dev.URL}
resources:
  pg:
    kind: compose
    file: compose.yaml
    ports: { db: { service: postgres, port: 5432 } }
    environment: { PG_PASSWORD: "${PG_PASSWORD}" }
  dev:
    kind: postgres
    server:
      host: localhost
      port: ${resource.pg.ports.db}
      user: postgres
      password: ${PG_PASSWORD}
```

### Running psql

The Postgres adapter runs `psql`, which has to be installed. It finds the server
as it does for the developer, so `server` can be left out. When `psql` is
missing, `attach` fails before it creates anything, and names it. The adapter
does not look for a `psql` inside a container.

Only the adapter knows how it talks to Postgres, so this can change later
without touching anything else.

### The role and the names of a database

- Each `postgres` resource has a role of its own, which owns its database. The
  role has admin access to the server, so that frameworks can create databases
  and install extensions. With it, an app could also delete the database of
  another worktree. The documentation says so.
- The outputs of a database include its name, user and password, besides its
  address. An app that reads the names from its variables uses the databases
  that wtctl made. This also goes for those that a framework would otherwise
  name itself, such as the test database of Django.
- wtctl removes only the database and the role that it made, and never what the
  application created. When a framework has made another database with that role,
  Postgres does not delete the role either. Both are then left behind, and a
  warning names them.
- This is not a failure, in `attach` neither. When `attach` creates the database
  again on the same server, it uses the role that is still there.
- When the server is a container of wtctl, all of this goes with the volume.

```yaml
namespace: root
resources:
  dev: { kind: postgres }
  test: { kind: postgres }
variables:
  DATABASE_NAME: ${resource.dev.NAME}
  TEST_DATABASE_NAME: ${resource.test.NAME}
```

### Containers

- The kind `compose` names a Compose file of the project. Each environment gets
  a Compose project of its own from it, and the file stays as it is. There is no
  kind for a single container, because a short Compose file does the same.
- wtctl understands only what makes two environments clash. It replaces that with
  a second file, which it gives to Compose on standard input.
- For `ports`, the config gives a name, the service and the port inside the
  container. The server picks the port on the host. Every other port is left
  unpublished.
- Bringing the project down removes its volumes too, with everything in them.
  This goes for `detach` and `cleanup`, and for an `attach` that creates it again
  because its settings changed. `rotate` keeps them, and so does an `attach` that
  applies a change in the Compose file.
- A container belongs to one worktree. Worktrees are temporary, so there is
  little need to share one between them, and it is not planned. A server that the
  developer starts can be shared already.

The Postgres image reads `POSTGRES_PASSWORD` only while its volume is empty. After
`rotate`, the server still has the old password. wtctl cannot know which values are
of that sort, so the documentation says it. A new value of the vault gets to the
containers with the next `attach`.

A container can be stopped, such as after the machine was restarted, while the
registry says that it is ready. `attach` calls `start` for every ready resource,
which starts it again. See [The interface](#the-interface).

### Suspending

`wtctl suspend` stops what an environment runs, and keeps its data, ports and
records. Only a person starts it: nothing tells reliably whether an environment
is still needed.

- The server records the suspension of an environment, not the state of each
  resource. All of them stop and start together, and one that has stopped is
  still ready.
- The suspension is recorded before anything stops, and deleted when everything
  runs again. In between it counts as unfinished. So a finished one always means
  that wtctl has left nothing running.
- Resources stop in the reverse of the order in which they start.
- `attach` resumes with `start`, which also applies changes. When it has to check,
  create or remove something that uses a resource which stays, such as a database
  on a server in a container, it resumes with `resume` before that. `exec`, `shell`,
  `rotate`, and `detach` before its steps, resume with `resume`, which starts
  everything as it was.
- An adapter says whether its resources can stop. A database on a server of the
  developer cannot, so an environment with nothing else is never suspended.

### Attaching again

An `attach` that fails keeps the environment and what was made, and fails with
an error that names the resource. The next `attach` continues from there. To
give up instead, the developer runs `detach`. When `attach` fails before a
resource is recorded, a new environment is removed again.

The config can change between two runs. For each resource, `attach` then does
this:

| The resource | What `attach` does |
| --- | --- |
| Has the same settings and is ready | Makes sure that it runs, and keeps its data |
| Has the same settings and is unfinished | Finishes the operation that was cut short |
| Has other settings | Brings it down, and creates it from scratch |
| Is no longer in the config | Brings it down |
| Is new in the config | Creates it |

- What uses an output of a resource that is rebuilt gets the new value, as for
  `rotate`. All other resources are left alone.
- What lives inside a resource that is removed or rebuilt is rebuilt too, although
  its own settings are the same. See
  [Links between resources](#links-between-resources).
- A resource that was removed is forgotten at once, before anything else is done.
  Its values go with it, so a rebuilt one has a new password and new ports. If it
  were still recorded as ready, a config that is changed back would find it there
  and leave it alone.
- An unfinished resource is finished from its record, and is not planned again.
- The secrets of a resource that stays are stored again when they have changed. So a
  password that was wrong can be corrected, and `cleanup` has the current one.
- A database that was rebuilt is empty, and `attach` says so. The hook
  `after-create` of its namespace runs again and fills it.
- Bringing a resource down uses its record, so a database is removed from the
  server it was created on.
- There is no flag for this. See [Starting afresh](#starting-afresh).

### Starting afresh

To get empty databases, or to rebuild everything, the developer runs `detach` and
then `attach`. The worktree gets a new environment, with another ID, other ports
and other names. Values of the vault that were stored for the old environment are
gone, and so is a config that was chosen with `attach --config`.

There is no `wtctl reset`, and adapters have no operation for it. If one is needed
later, it is a command that runs `detach` and then `attach`, and nothing else.

### A setting without a value

A setting can refer to a value of the vault or a variable of the shell that is
missing. wtctl needs it to create the resource, so `attach` fails before it
creates anything. The error lists every value that is missing, and the command
that stores one in the vault.

A missing value that only variables need is a warning, as before.

### Two commands at once

Each environment has a lock, a file in the state directory. Whoever starts, stops
or removes its resources holds it: `attach`, `lease`, `rotate`, `suspend`, `detach`
and `cleanup`, and also `exec` and `shell` when they resume. Compose would otherwise
leave some containers running and others not, when one command stops a project and
another starts it.

- A command that has to wait says so. Afterwards it asks the server again, because
  the environment can be suspended, resumed or gone by then.
- The programs that the holder starts hold the lock too, because `docker` goes on
  when wtctl is killed.
- Nobody holds it while hooks or the program of `exec` run. A step can call
  `wtctl exec`.
- `attach` takes it before it reads the generated values, so it never puts back one
  that `rotate` replaces meanwhile.
- Commands in different environments never wait for each other, and the server holds
  nothing between requests.
- Two runs of `attach` that are both the first in their worktree have an environment
  each, and one can be left without a worktree. `wtctl status --all` shows it, and
  `cleanup` removes it.
- When `attach` has created or started a resource and its record is gone, `attach`
  removes the resource again. One that ran already is left alone.

### What `exec` does

`exec`, `env` and `shell` fill in variables, and make generated values that are
missing, as before. They do not check whether a resource is ready, and they
create and change none.

- `exec` and `shell` start the resources of a suspended environment before the
  program. They ask only the server whether it is suspended, and never the tool,
  because `exec` runs often. `env` starts nothing, and warns.
- The outputs of a resource are known once it is recorded, before it is created.
  A program that starts too early gets the right address and fails to connect,
  as with any service that is still starting.
- A resource that was added to the config since the last `attach` has no
  outputs yet. As for a missing value of the vault, there is a warning, which
  names `wtctl attach`, and what depends on it is not set.
- When the settings of a resource have changed, `exec` uses the resource as it
  is until the next `attach`.
- `exec` never replaces a generated value that belongs to a resource or that a
  resource uses, because the resource would keep the old one. When the generator
  was changed in the config, the old value stays until the next `attach`. When the
  value cannot be decrypted any more, there is a warning, which names
  `wtctl attach`, and what depends on it is not set.

### Asking before something is destroyed

A command that destroys an environment asks first, and lists what will be
deleted. These are `detach` and `cleanup`. `rotate` asks only when a resource
would lose its data.

- `--yes`, or `-y`, answers the question in advance. It is spelled the same on
  every command.
- Without a terminal, nothing is asked. The command fails and names `--yes`.
- The rule is the same in every worktree. The main checkout is no exception.
- `attach` does not ask, although it can bring a resource down. This is rare,
  and `attach` says which resources it rebuilt or removed, and why. A new version
  of an image is no such case: it is a change in the Compose file, not in a
  setting, and keeps the data.

### When a removal fails

`detach` and `cleanup` bring down the whole environment. The adapter of each
resource removes it, such as a database and its role, and the server then drops
the environment with everything that it kept of it.

When an adapter cannot remove a resource, for whatever reason, the command goes
on with the others, drops the environment, and succeeds. A warning names what
was left behind, where it is, and the adapter's reason. The developer can then
delete it by hand. wtctl keeps no other trace of it: it is a tool for
development, where a leftover does little harm.

`attach` does not go on in this way. When it has to bring down a resource and
cannot, it fails, and the developer can run `detach` first.

### Rotating values

`wtctl rotate` replaces every generated value in its scope, and the passwords of
resources are among them. A resource that uses a value that was replaced has to
get the new one, whether the value is its own or that of a variable.

- An adapter has an operation for this, `renew`, which keeps the data. The
  Postgres adapter changes the password of the role. A container is replaced by a
  new one with the same volumes.
- When an adapter cannot keep the data, `rotate` asks first. This is built with
  the first adapter that needs it. Postgres does not.
- The server marks the resources as unfinished in the same step in which it
  replaces the values. The adapters then renew them in the sorted order. When
  this is cut short, the next `attach` finishes it.
- `attach` does the same for a value whose generator was changed or that cannot
  be decrypted any more.

### How a change is noticed

The server keeps a hash of the kind and the settings that each resource was
created with. `attach` makes the hash again and compares the two.

- The hash is made from the parsed settings of one resource, with references
  filled in. Spaces, comments, quotes, the order of settings and the file they
  are in make no difference. The order of a list does.
- Three kinds of value go in as they are written, such as `${vault.PG_ADMIN}`:
  secrets, generated values, and outputs of other resources. Of a secret setting,
  only the references go in. A password that the config itself holds is left out,
  because a weak one could be guessed from the hash. A new admin password
  does not rebuild a database, and neither does `rotate`. When a generated value
  or an output changes, the graph says which resources to renew.
- A value of the shell that is not secret goes in as the value. An `attach` from a
  shell in which it differs rebuilds the resource, and says so.
- The settings are sorted, and separated so that no two different sets give the
  same text.
- The hash is SHA-256, which stays the same in every version of wtctl. A number
  for the form of the text is stored with it. When a later version forms the
  text in another way, it stores a new hash, and rebuilds nothing.
- The core does this without knowing what the settings mean. So a setting that
  is written out with its default value counts as a change.

A hash of the whole file would not do. It changes with every comment, and stays
the same when a value from another file or from the shell changes.

## Proposed

### Everything runs from a record

```
 config settings
       |  plan
       v
    record  ---> the server stores it as "unfinished"
       |
       +--> create    then the server marks it "ready"
       +--> start     when it is ready, and stays so
       +--> stop      the same, and resume starts it again
       +--> renew     the same as create, for a new value
       +--> remove    then the server forgets it
       +--> outputs   (URL, HOST, PORT ...)
```

- The record is stored before anything is created. After a crash, it is enough
  to finish the work or to remove what was left behind.
- The record is all that removal needs, because `cleanup` has no config.
- The record names secrets, generated values and outputs of other resources, and
  never holds them. So they can change without a new record. It holds all other
  settings that the adapter needs, also those from the shell.
- A resource is ready or unfinished. When it is unfinished, the server also keeps
  which operation was begun.
- Outputs are worked out from the record, without asking the tool, because
  `exec` needs them each time it runs.
- The server does not drop an environment and forget its resources by accident.
  Whoever removes one says what became of each: removed, or left behind. The
  database enforces it.

### The interface

A sketch, to show what each side knows:

```rust
trait Adapter {
    const KIND: &'static str;
    const SCHEMA: &'static str; // the JSON Schema of its settings
    const CAN_STOP: bool; // false by default
    type Settings; // the adapter's part of the config, parsed
    type Record; // enough to find the resource again

    fn parse(written) -> Result<Settings, Problems>;
    fn output_names(settings) -> Names;
    fn is_place(setting) -> bool; // such as the address of a server; false by default
    fn outputs(record, values) -> Outputs; // says which are secret

    async fn check(settings, values, folder);
    async fn plan(settings, values, name, folder) -> Plan;
    async fn create(record, values, folder);
    async fn start(record, values, folder) -> Effect; // does nothing by default
    async fn stop(record); // does nothing by default
    async fn resume(record, values, folder); // does nothing by default
    async fn renew(record, values, folder);
    async fn remove(record, values) -> LeftBehind;
}
```

- `parse` and `output_names` contact nothing, so `validate` needs no tool. They
  accept settings whose references are not filled in.
- `check` runs for every resource before the first one is created. It looks for
  the tool. When the server is not a resource of wtctl, it also looks at whether
  that can be reached, and whether the user can create what is needed there.
- `plan` says what the record holds, and which values it needs, such as a password
  or a port. The server makes them with the generators it has. `plan` can look
  something up, but changes nothing.
- `values` holds what the server made for the resource, and the secrets that the
  record names, such as an admin password. The core looks them up.
- `folder` is that of the namespace in the worktree. It is not in the record, because
  a worktree can be moved. `remove` does not get it, because it has to work without a
  worktree.
- `create` can be run twice, and finishes what is there.
- `start` makes sure that a resource which was created runs, and keeps its data. It
  fails when the data is gone, and says whether it changed anything. When it fails, the
  resource stays ready, and the next `attach` tries again.
- `stop` keeps all data. Like `remove`, it needs no worktree, and it succeeds when
  nothing runs.
- `resume` starts a resource as it was when it was stopped, and applies no change of the
  worktree. It fails like `start` when the data is gone.
- `remove` succeeds when the resource is already gone. It returns what it had to
  leave behind because the application created it.
- `renew` keeps the data.
- No operation touches anything that wtctl did not create.

Each adapter has its own types for settings and records. The set of adapters hides
them, so that the core sees opaque data.

There is no operation that clones a resource or fills it with data. A resource
starts empty, and the project's hooks do the rest.

### Names

The core makes the name of a resource, such as that of a database, and gives it to
the adapter.

- It is built from the ID of the project, the ID of the environment, the
  namespace and the name of the resource. It does not change with the branch.
- Postgres cuts a name at 63 bytes. wtctl stays well below that, because frameworks
  add to the name, such as Django with `test_`. When a name is too long, both IDs
  stay whole, and the rest is cut and ends in a short hash of the full name.
- The role has the same name as its database.

### What `status` shows

`wtctl status` lists each resource with its namespace, name, kind and state, which
is `ready` or `unfinished`. For an unfinished one, it names `wtctl attach`. It
shows no secret, and contacts no tool.

An environment has no state of its own for this. The states "Provisioning" and
"Failed" of the requirements both become a resource that is unfinished.

### Links between resources

The server stores which other resources each one depends on. The config may
have changed by the time a resource is removed, and `cleanup` has none.

There are two kinds of link:

- **Uses:** a container that is given the address of a database only uses it.
- **Lives inside:** a database lives inside the server it is on. The adapter
  says which of its settings names that place.

Both are stored, and both decide the order. When something is to be removed
and cannot be, such as a database whose server is suspended, this is no error and
no warning if what it lives inside is removed too. wtctl still tries, because the
server can keep its data in a folder or an external volume, which stays.

### Which server psql reached

Without `server`, `psql` picks the server from the caller's shell. `cleanup`
may run in a shell that leads to another one. It would find no database there,
take it for removed, and leave the real one behind. So `plan` asks `psql` which
server it reached, and the record keeps that.

`psql` often reaches a local server through a Unix socket, where the server can
trust the name of the user of the machine. An app that uses a role and a password
cannot rely on that. So the outputs then give `localhost` and the port of the
server. `attach` connects there as the new role, and fails with the address when
that does not work.

### Order and failure

- Resources without a link between them are sorted by namespace and name, so the
  order is always the same.
- `attach` stops at the first failure. What was finished stays recorded, and
  running it again continues from there.

## Corrections to the requirements

These are made in the change that delivers each requirement, once agreed.

| Requirement | Correction | Follows from |
| --- | --- | --- |
| RES-2, RES-3 | New operations: `renew`, `start`, and `stop` with `resume`. No operation that resets a resource or lists what an adapter owns, because nothing calls them | [The interface](#the-interface) |
| RES-7 | The config chooses how environments are kept apart only where an adapter offers a choice. Postgres offers none | [The role and the names of a database](#the-role-and-the-names-of-a-database) |
| RES-8, RES-9 | Dropped. A resource always starts empty, and the project's hooks fill it | [The interface](#the-interface) |
| ENV-8 | The main checkout needs no flag of its own. That the server never releases or removes its environment on its own stays | [Asking before something is destroyed](#asking-before-something-is-destroyed) |
| ENV-10 | `attach` removes what the config no longer lists, and rebuilds what changed, without a flag | [Attaching again](#attaching-again) |
| ENV-11 | `detach` and `cleanup` ask before they delete anything, unless `--yes` is given. `rotate` does so when data would be lost | [Asking before something is destroyed](#asking-before-something-is-destroyed) |
| ENV-13, CLI-5 | There is no `wtctl reset`. The developer runs `detach` and then `attach` | [Starting afresh](#starting-afresh) |
| POOL-4 | `detach` gives a pooled worktree back, so every lease gets a new environment | [Starting afresh](#starting-afresh) |
| CLI-4 | `cleanup` does not retry removals that failed, because nothing is kept of them | [When a removal fails](#when-a-removal-fails) |
| SRV-13 | The same for unattended removal. How it tells a person what was left behind is settled in phase 4 | [When a removal fails](#when-a-removal-fails) |
| VLT-2, VAR-10 | A missing value is an error in `attach` when a resource needs it | [A setting without a value](#a-setting-without-a-value) |
| VAR-10 | A variable can also refer to the outputs of a resource | [Resources belong to a namespace](#resources-belong-to-a-namespace) |
| GEN-1, GEN-2 | Resources have generated values too. One that a resource uses is replaced by `attach` or `rotate` only, so starting the program again is not enough | [What `exec` does](#what-exec-does) |
| GEN-4 | `rotate` also replaces the generated values of resources, such as passwords | [Rotating values](#rotating-values) |
| PG-2 | A role for each `postgres` resource, not one for each environment | [The role and the names of a database](#the-role-and-the-names-of-a-database) |
| DKR-4, and phase 3 of the roadmap | Shared containers move to "Direction, not yet committed" | [Containers](#containers) |
| AGT-2, and section 4 | An agent runs `wtctl detach --yes`, because it has no terminal | [Asking before something is destroyed](#asking-before-something-is-destroyed) |
| Section 5, "Resource" | A port is a generated value, and a cache directory is a copied folder. Neither is a resource | [Words](#words) |
| Section 5, environment states | "Provisioning" and "Failed" become the state of a resource | [What `status` shows](#what-status-shows) |
| Section 13 | Two questions are answered: two commands at once, and a setup that was killed | [Two commands at once](#two-commands-at-once), [Attaching again](#attaching-again) |
| Product principles, in the constitution | "A destructive operation needs a confirmation or an explicit flag" gets an exception: `attach` brings down a resource whose settings changed or that the config dropped | [Attaching again](#attaching-again) |
| Known risks | The role of a database can change and delete everything on its server | [The role and the names of a database](#the-role-and-the-names-of-a-database) |

Three other files change with them:

- The spec `variables` says that a value of the shell is never sent to the server
  or stored. One that a resource uses is.
- `docs/constitution/rust.md` says that `wtctl-config` owns the JSON Schema. The
  part for each kind belongs to its adapter.
- `openspec/config.yaml` repeats the principle on destructive operations, and gets
  the same exception.

## The changes

In this order, and each in a pull request of its own. Postgres is the first real
test of the interface, and can still change it.

| # | Change | What it delivers | Depends on |
| --- | --- | --- | --- |
| 1 | `add-resource-records` | The server stores the namespace, name, kind, record, state, links and settings hash of each resource | None |
| 2 | `add-adapters` | The interface, and creating, resuming, rebuilding and removing in order, tested with a fake adapter | 1 |
| 3 | `add-resource-config` | `resources` in the config, the one graph, references such as `${resource.dev.URL}`, and resources in `wtctl status` | 2 |
| 4 | `add-resource-renewal` | `rotate` and `attach` renew the resources whose values were replaced, and `exec` leaves those values alone | 3 |
| 5 | `add-confirmation` | `detach` and `cleanup` ask first, and take `--yes` | 1 |
| 6 | `add-postgres` | Databases on a running server, through `attach`, `detach`, `cleanup` and `rotate` | 4, 5 |
