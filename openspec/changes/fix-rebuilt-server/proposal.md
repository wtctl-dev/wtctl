# Proposal

## Why

A database can be on a server that is itself a resource of the environment, such as a service of a Compose file. When a
setting of that Compose resource changes, `wtctl attach` removes the server with its volumes and creates it again. The
database is gone, but `attach` still takes it for ready, because its own settings are the same.

This is what happens after one more port is added under `ports`:

```
error[resource_failed]: the resource api.dev may not have its new values yet: `psql` failed: connection to server at "localhost"
(127.0.0.1), port 29114 failed: Connection refused ...; run `wtctl attach` to finish it
warning: the resource api.stack was removed, because its settings have changed
```

Running `wtctl attach` again fails in the same way each time. Only `wtctl detach` and then `wtctl attach` help, and no
message says so.

`docs/design/resources.md` already says what should happen: "What lives inside a resource that is rebuilt is rebuilt too."
This was to come with containers, in phase 3, and was never built. This change belongs to phase 3.

## What Changes

- When `attach` removes a resource, it also rebuilds every resource that is inside of it and stays in the config. That is a
  database on a server in a container, and also one that takes the address of this server from another database.
- `attach` says so, and names the cause: "created the resource api.dev from scratch, without the data it had, because the
  resource api.stack that it was in was removed or rebuilt". In JSON, its `action` is `rebuilt`, as for changed settings.
- The create hooks of its namespace run again, as for every resource that is created.

### Out of scope

- Keeping the data. Changing `ports`, `services` or the names in `environment` of a Compose resource removes its volumes, as
  the README says. Whether some of these changes could keep them is a question of its own.
- Asking before the data is removed. `attach` does not ask when settings change (ENV-10).
- Repairing an environment in which `attach` has failed like this already. `wtctl detach` and `wtctl attach` start it afresh.
- A resource that only uses another one, such as a Compose service that is given the address of a database. It gets the new
  values and keeps its data, as before.

### Requirements delivered

- **ENV-10** and **PG-5**, which do not hold today in this case.

This change also corrects `docs/prd.md`: ENV-10 names resources that are inside of another one.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resources`: what `attach` does with a resource that is inside of one that it removes.

## Impact

- **Code:** the comparison of the config with the records in `src/orchestrator/resources`, and the messages of `attach`.
- **Public interface:** no command, error code or field in JSON is new.
- **Stored data:** none changes. The record of a resource says since #37 which ones it is inside of.
- **Dependencies:** none are new.

## Depends on

None
