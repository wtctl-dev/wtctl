# Design

## Context

`wtctl-registry` keeps environments, generated values and values of the vault. A
generated value belongs to a variable, by namespace and name. No foreign key
cascades, so whoever removes an environment has to say what becomes of all that it
has. The CLI makes each change with one request, which is safe to repeat.

`docs/design/resources.md` holds the design that all changes for resources share.
This document covers what is particular to the record.

## Goals / Non-Goals

**Goals:**

- The server can tell of every resource, whatever happened to the command that made
  it.
- The server knows nothing about any kind of resource.

**Non-Goals:**

- Deciding what to create, rebuild or remove. That is up to the orchestrator.

## Decisions

### 1. The table

One row for each resource, with `(environment, namespace, name)` as its key:

| Column | Holds |
| --- | --- |
| `kind` | The name of the adapter |
| `record` | JSON that only the orchestrator and the adapter understand |
| `uses` | JSON: the resources and the generated values that it uses |
| `settings_form`, `settings_hash` | The form of the hashed text, and the hash |
| `state` | `ready` or `creating` |

`state` says which operation was begun, because a later change adds a second one. In
Rust it is an enum, and only the module `store` knows the texts.

`uses` is a list in the row, and not a table of its own with foreign keys. A database
can be rebuilt while something that uses it stays, and a foreign key would forbid
that. The server reads the list to find out who uses a value, which is a matter of a
few rows.

*Alternative:* the server understands the record. Then every new adapter would change
the server.

### 2. Values of a resource are generated values

`generated_value` gains a column `resource`, which is empty for a variable. In Rust,
the owner is an enum, `Variable` or `Resource`, and only `store` knows the column. The
index that keeps ports unique then covers both kinds of owner, and the generators do
not change.

The table is built anew, because SQLite cannot change a primary key. As in the step
before it, its values are made again. There is no release yet, so nothing has to be
carried over.

Until `add-resource-renewal`, `rotate_values`, `make_values` and `values` look only at
the values of variables.

*Alternative:* a second table for the values of resources. The rule that a port is
unique would then need a check across two tables.

### 3. Secrets that a command supplies

A password can also come from the shell or be written in the config. The table
`resource_secret` keeps those, by environment, resource and name, always encrypted.
The place that a value is encrypted for includes the resource, so a value that is
copied to another row cannot be decrypted, as for the other tables.

### 4. The requests

| Request | Does |
| --- | --- |
| `RecordResource` | Writes the row as unfinished, makes the values, stores the secrets, and answers with all of them |
| `FinishResource` | Makes it ready. The answer says whether there was a row |
| `ForgetResource` | Deletes the row, its values and its secrets |
| `ListResources` | Every row, with no value and no secret |
| `ReadResources` | The same, with the values and the secrets. One that cannot be decrypted is named without its text |

`ListResources` and `ReadResources` are apart for the reason that `ListValues` is apart
from `MakeValues`: a secret leaves the server only for a command that needs it.

`RemoveEnvironment` gains the list of resources that the caller has dealt with. When
the environment has another one, the answer is the new error kind `HasResources`. For
now, the CLI sends an empty list.

### 5. Platforms

Nothing here differs between Linux and macOS, or would on Windows.

### 6. Tests

- **In `wtctl-registry`:** recording, recording again, finishing, forgetting twice, an
  environment that is gone, one with a resource that the caller does not name, a
  password that is not in the file, a lost key, and a port next to that of a variable.
- **In the protocol:** nothing new. The requests are plain data.
- **Through the binary:** the tests that exist still pass. They cover the step of the
  layout.

## Risks / Trade-offs

- [The step deletes the generated values that exist] → Ports and texts are made again
  by the next command. No version has been released.
- [The server stores JSON that it cannot check] → Only the same version of wtctl writes
  and reads it, because the CLI and the server must be the same version. After an
  upgrade, an old record is read by a newer adapter, so an adapter has to accept the
  records of the versions before it, from the first release on.
