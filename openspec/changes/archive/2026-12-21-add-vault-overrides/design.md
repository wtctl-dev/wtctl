# Design

## Context

`add-vault-values` keeps the values of a developer by project, in the table
`vault_value`. The registry removes the generated values of an environment before
its row, because the database refuses to delete an environment that still has some.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- The config of the project says nothing about the exception.
- An agent cannot change what another worktree gets by accident.

**Non-Goals:**

- Making it common. The shared value is the normal case.

## Decisions

### 1. By environment, and not by worktree

A worktree has at most one environment, so both mean the same until it is detached.
The server knows environments and has an ID for each. It knows a worktree only by
its last known path, which nothing may rely on. A value of a worktree would need a
new way to tell folders apart, and nothing would ever remove it.

Ports and generated texts go with the environment as well. A copy that is attached
with `--override` gets a new environment, and so starts with the value of the
project.

### 2. The flag

`--environment` takes no value and always means the environment of the current
worktree. Without it, `set` and `remove` work on the project, whichever worktree
they are run in. No command falls back from one to the other.

*Alternative:* `--worktree`. It promises something that lasts as long as the
folder.

### 3. Which value applies

```
 does the environment have a value?   --yes-->  can it be decrypted?  --yes-->  use it
        | no                                           | no
        v                                              v
 does the project have one?                      it counts as missing
        | yes: the same question
        | no:  it counts as missing
```

A value that cannot be decrypted does not lead to that of the project. Somebody
wanted another one here, and the program would otherwise write to the shared
account without a word.

### 4. The table

A table of its own, `vault_override`, with the environment, the project and the name
as its key and the encrypted bytes. The project is that of the config in force. It
can be another one than the environment was made for, because `attach --config` can
take a config of another project and keeps the environment. Without the project in
the key, that config would get what was stored for the first one. The value is there
again when the worktree goes back.

The table refers to `environment` without `ON DELETE CASCADE`,
as `generated_value` does, and the module that owns it destroys its rows when the
environment is removed.

*Alternative:* a column for the environment in `vault_value`, which is empty for
the project. SQLite takes two empty values in a key for different ones, so the
database could not keep a name from being there twice.

### 5. The requests

Those of `add-vault-values` get a scope: a project, or an environment together with
the project. For reading and listing, the server picks the value that applies there. So the rule of decision 3 is in one place, and one answer is one
read.

A request that names an environment counts as a use of it, as every command in its
own worktree does. When the server does not know the environment, `set`, `remove`
and the reading for `env`, `exec` and `shell` fail with `not_attached`. Otherwise a
worktree that is detached while `exec` runs could give its program the shared key.
Only listing goes on, with the values of the project.

An answer can be up to 64 MiB, and a request 1 MiB as before. One request holds at
most one value, but an answer holds all that a namespace needs, and JSON can make a
value six times as long.

*Alternative:* several requests with a few values each. The values would then come
from different moments.

`remove` can be sent again when the connection is reset. When the second request finds
nothing, the first one has most likely removed the value, so it counts as removed, as
`cleanup` does with an environment.

### 6. A value belongs to its row

The name of the table and the key of the row go into the encryption as associated
data, for generated values too. Whoever can write to the database, but does not have
the key, can then not put one value in the place of another. An older value of the
same row can still be put back.

Values that were encrypted without it cannot be decrypted. None was ever released.

### 7. Platforms

Nothing here differs between systems.

### 8. Tests

- **In `wtctl-registry`:** the environment before the project, one that cannot be
  decrypted, one that was copied to another row, one environment with two projects,
  and an environment that is removed.
- **Through the binary:** two worktrees with different values, going back, `list`
  with a snapshot, `detach` and `attach` again, a config of another project, many long values,
  a removal whose answer is lost, and the errors.

## Risks / Trade-offs

- [After `detach` and `attach`, a worktree uses the shared key without a word] →
  Everything else of the environment is gone too. The documentation says so, and
  `wtctl vault list` shows where each value comes from.
- [Somebody stores a new value for the project and sees no change in a worktree
  that has its own] → `list` shows it, and the output of `set` says that the value
  is that of the project.
