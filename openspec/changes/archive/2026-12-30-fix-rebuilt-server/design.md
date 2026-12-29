# Design

## Context

`attach` compares each resource of the config with its record. When the hash of the settings is another one, the resource is
removed and created again. Otherwise it is kept. Each one is looked at on its own.

A setting such as `port: ${resource.stack.ports.db}` counts by its reference and not by its value, so that a new port does
not rebuild anything. So the hash of a database is the same after its server was rebuilt.

`add-suspend` gave each record the names of the resources from which it takes its place, in `hosts`. `is_inside` follows them
until it finds one that wtctl runs. `detach` and `attach` use it to stay silent about a database that goes with its server.

## Goals / Non-Goals

**Goals:**

- `attach` succeeds, and no resource is called ready that is gone.
- A person can see from the output which data is gone, and why.

**Non-Goals:**

- Removing less than today when settings change.

## Decisions

### 1. What is rebuilt

After the comparison, each resource that would be kept is looked at once more. When it is inside of one that is about to be
removed, it is removed and created again too. This goes in the order in which resources are created, so that a server comes
before what is on it. A database can also take its address from another database, which is then the one that is on the server.

Only a server that wtctl runs counts, as before. `is_inside` becomes `host_among`, because the output needs the name. When
`test` takes its address from `dev`, and `dev` is rebuilt on a server of the developer, the server and `test` stay as they
are.

The answer comes from the record and not from the config. The record says where the resource is now, and the config where it
will be. If `dev` moves from a container to a server of the developer, and `test` takes its address from `dev`, the settings
of `test` are the same, but its database goes with the container.

It does not matter why the server goes: its settings have changed, or the config no longer has it.

*Alternative:* put the settings of the server into the hash of the database. All hashes would change, and with a new form
nothing is rebuilt once. It would also rebuild for a server that wtctl does not run.

*Alternative:* ask the server whether the database is there, and create it when it is not. A database that somebody dropped
by hand would then come back empty without a word, and `attach` would have to contact every server each time.

### 2. The order

Nothing changes here. What is removed goes in the reverse order of the links, so the database goes before its server, and it
is created after it. Each one that is removed is forgotten at once. When `attach` is cut short, the next one therefore finds
no record of a database that is gone, and creates it.

All checks still come first. The database counts as one that is to be created, so `attach` looks for `psql` before it removes
anything.

A server that does not run, as in a suspended environment, cannot drop the database. Mostly the data goes with the volumes of
the server, but a folder or an external volume keeps it, and the new database would be the old one. So before `attach` records
a new resource that takes its place from another one, it removes what is there under the same name. The name holds the ID of
the environment, so nobody else can have made it. This does not depend on what an earlier run remembered, so it also works
after `attach` was cut short between removing and creating.

*Alternative:* start the server before it is removed. That takes longer, and fails when the server cannot start, which can be
why its settings were changed.

*Alternative:* warn that the data may still be there. The warning would come each time, although the data is mostly gone.

### 3. What is said

`attach` has two reasons for removing a resource, and gets a third, which holds the name of the server. The reason also goes
to the resource that is created again, because "its settings have changed" would be wrong there. `action` in JSON stays
`rebuilt`. Whoever reads it has to know that the data is gone, and `resources` lists the server beside it.

### 4. Hooks

Nothing changes here either. The create hooks are due when a resource of their namespace is created. A database in the
namespace `api` on a server that `infra` declares makes the hooks of `api` due.

### 5. Platforms

Nothing here differs between Linux and macOS, or would on Windows.

## Risks / Trade-offs

- [More data is removed than before] → With a volume of the Compose file, the data was gone before too, and only the record
  said otherwise. Data in a folder or in an external volume outlives the server, and `attach` now drops the database from it.
  Before, `attach` failed there as well, and the data in an environment is disposable (ENV-11).
- [A resource that is created inside of another one takes one more call to the server] → It is short, and the server has just
  been contacted. A database on a server that the config names by its address is created as before.
- [The app has created databases with the role of the resource] → The warning that the role was left behind also comes when
  the server goes right after. `detach` does the same today.
- [An environment from before #37 has no `hosts` in its records] → It behaves as before this change. There is no release yet,
  and `detach` and `attach` renew the records.
