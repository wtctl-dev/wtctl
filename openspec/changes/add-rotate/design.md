# Design

## Context

With `add-ports`, the server keeps generated values in one table, known by
environment, namespace and variable. `make_values` adds what is missing, and
replaces a value whose generator was changed. Nothing replaces a value while the
config stays the same, and nothing but the end of the environment removes one.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- One rule that is easy to remember: the old value is thrown away, and a new one
  is made if the config asks for it.

**Non-Goals:**

- Finding out which programs use a value.

## Decisions

### 1. One command for replacing and for clearing up

| Command | Asked for by the config | No longer asked for |
| --- | --- | --- |
| `wtctl rotate` | all are replaced | all are removed |
| `wtctl rotate web.PORT` | this one is replaced | this one is removed |

*Alternatives:*

- *A command of its own that brings an environment in line with the config.*
  It would be one more command to know, for something that does little harm when
  it is left undone.
- *Clearing up in `attach`.* Nobody attaches a worktree that is attached.
- *Clearing up in every command.* One `exec` with a config that is half edited
  would cost somebody a port.

The word is the usual one for replacing a secret, which the next generators
will often make.

### 2. Without a name, everything

There is no flag for it and no question. What an environment holds is
disposable, and the output names what was replaced. `env` and `exec` without a
name work on the namespace of the folder. `rotate` works on all of them, because
the values belong to the environment. The help of the command says so.

### 3. One request

| Request | Holds | The server |
| --- | --- | --- |
| `rotate_values` | environment, the wanted values, and the name of one or nothing | replaces and removes, and answers with the names of both |

The CLI sends what the config asks for, as it does with `make_values`, and the
server compares it with what it has. All of it is one transaction.

The server deletes the old values first, and then makes the new ones. What that
gives depends on the sort of value:

| Sort | Examples | `rotate` |
| --- | --- | --- |
| Made up | a text | always makes another one |
| Claimed from what the machine has | a port | gives it back and claims one that is good to use, which can be the same |

What matters for a claimed value is that no one else has it, and not that it is
another number. A port that a program is using is never given, so a clash is
solved by this. The choice is random, so the same port comes back only rarely.
A later generator for something that the machine has only a few of belongs to the
second sort.

If the connection is reset and the CLI sends the request again, the values may be
rotated twice. The result is the same as that of doing it once: new values. A
value that was removed the first time is then missing in the second answer, and
is not named in the output.

With the name of one value, the others that are missing are not made. The next
`env` or `exec` does that.

### 4. Names

A name is read as in a reference: `PORT` is in the namespace of the folder, and
`web.PORT` names it. So the command needs no `--namespace`. With a namespace in
the name, it does not have to be in the config, because the namespace itself may
have been taken out.

A name that cannot be rotated has one error code, whether the variable has a
fixed value or does not exist, because the caller does the same about both. The
message lists the names that work, so that an agent needs no second command to
find them.

### 5. Status

`wtctl status` has the values of the environment already, for the ports. To know
which are left behind, it now also reads the config. It worked without one until
now, and goes on to: when the config cannot be used, it does not know, and says
nothing in the human form.

A variable that had a generator and now has a text is left behind as well.

### 6. Platforms

Nothing here differs between systems.

### 7. Tests

- **In `wtctl-registry`:** all values, one value, one that is left behind, and no
  free port, after which everything is as it was. A port that is in use is
  replaced by another one.
- **Through the binary:** `rotate` in two worktrees with `exec` before and after,
  a name with and without a namespace, `not_generated`, snapshots of the output,
  and `status` with a value that is left behind.

## Risks / Trade-offs

- [Somebody rotates everything and wanted one value] → The ports are only
  numbers. With generated text, data that was made with an old key may become
  unreadable, such as sessions. The help says so, and an environment is
  disposable.
- [A running app keeps the old port, and another environment could get it] →
  wtctl checks whether a port is in use before it gives it away.
