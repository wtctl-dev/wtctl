# Design

## Context

The registry knows each environment by its ID and project, and nothing more.
`detach` sends `remove_environment`, which deletes the environment and its
generated values in one transaction, and succeeds when there is no such
environment. `status --all` lists the project's environments with
`list_environments`, and calls those that no listed worktree has `unmatched`.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- One way to remove an environment that no worktree can name, which works
  wherever the person is.
- Enough on the screen for a person to recognise an environment.

**Non-Goals:**

- Deciding on behalf of a person what is left behind. An environment that no
  worktree here has may belong to another clone, or to a worktree that was
  moved where git does not list it.

## Decisions

### 1. `cleanup` is `detach` by ID

| Command | Finds the environment | Runs in | Removes |
| --- | --- | --- | --- |
| `wtctl detach` | through `.wtctl` in the worktree | the worktree | the environment and the `.wtctl` folder |
| `wtctl cleanup <id>...` | by the ID it is given | any folder | the environment |

Both send the same request, so an environment is removed the same way whichever
command is used. `cleanup` changes no file in any worktree: it has no path it
may rely on. A `.wtctl` folder that is left in a worktree makes that worktree
`unknown`, and `attach` gives it a new environment.

It asks for no confirmation. Naming the ID is the explicit act, and the data
of an environment is disposable (ENV-11). A wrong choice costs that data and
the port numbers, and `attach` gives the worktree a new environment.

*Alternatives:*

- *`wtctl detach <id>`.* `detach` is an agent command. With an ID, an agent
  could remove another worktree's environment.
- *`destroy`.* That is the name of a lifecycle point, which `detach` reaches
  too.
- *`cleanup-orphans`.* wtctl cannot tell that an environment is an orphan, and
  every other command is one word.

### 2. Any folder

A deleted clone leaves no folder whose config names its project, and a linked
worktree whose repository was deleted is no longer a worktree to git. So
`cleanup` needs no worktree, no config and no project. IDs are unique across
the machine, and an ID of another project is removed like any other.

Inside a git worktree, the command lists the worktrees as `status --all` does,
and reads the `.wtctl` folder of each. When one of them has a named
environment, it fails with `environment_attached` before anything is removed.
The message names that worktree and `wtctl detach`. A worktree whose folder
cannot be read does not stop the command, because the person named the ID.

Outside a worktree, which includes a bare repository and a linked worktree
whose repository is gone, there is nothing to compare with, and the command
goes on. When git is missing or fails in a way the command does not expect, it
fails with `git_failed`, because it cannot tell whether it is in a worktree.

### 3. An ID that the server does not know

The command removes every environment it can, and then fails with
`environment_not_found` if one or more were unknown. The message names them,
and those that were removed.

A typo does not pass for success, and a run that was cut short does no harm
when it is run again: the output of the first run named what was removed.

In JSON, the error document holds `removed` and `not_found`, two lists of IDs,
beside `code` and `message`, as `config_invalid` holds `problems`. A script
then knows what happened without reading the message.

When a request fails after some environments were removed, such as because the
server stopped, the command fails with that request's error code, and the
message and `removed` in JSON name what was removed before. Otherwise a second
run would report those as not found, and nothing would have said why.

The CLI sends a request again when the connection is reset. If the server had
removed the environment before the reset, the second request finds nothing. So
an environment that is not found on a request that was sent again counts as
removed: most likely, the first request removed it. Without its answer, there is
no last known path to show.

`remove_environment` answers with what the server kept of the environment, if
it was there: its ID, last known path and last use. `cleanup` needs no project,
so it cannot list the environments first, and this is where it learns the last
known path it shows. `detach` does not use the answer.

### 4. The last known path

`attach` sends the path of the root of the worktree with `create_environment`,
and with the `make_values` it sends for an environment that is there already.
`env`, `exec` and the other commands do not send it. The server keeps the last
one it was sent.

| Field | Holds | Used for |
| --- | --- | --- |
| `last_known_path` | the root of the worktree at the last `attach` | showing it to people |

The rule that the server records no path was there because folders are moved,
copied and deleted without the server knowing. That stays true: the server
never uses the path to find a worktree, to tell whether one exists, or to
decide anything. Its name says that it may be out of date, and so does every
place it is shown.

In a path that is not valid UTF-8, the bytes that are not are replaced by
U+FFFD, because the path is only shown.

### 5. The last use

| Field | Holds |
| --- | --- |
| `last_used` | when a command in the worktree last used the environment, in seconds since 1970 |

The requests that commands send for their own worktree's environment set it:
`create_environment`, `find_environment`, `make_values`, `rotate_values` and
`list_values`. So do `attach`, `status`, `env`, `exec`, `shell` and `rotate`.
`list_environments`, which `status --all` sends, does not.

`status --all` also sends `find_environment`, for a worktree whose environment
is not among those of the project, as when it was attached with a config of
another project. So `find_environment` says who asks: a command for its own
worktree, which sets the last use, or an onlooker, which does not.

A request changes the field only when it is more than a minute old. `exec` is
run many times a minute by an agent, and the update must not become a write to
disk each time. The update is part of the request's own transaction.

Phase 4 needs the same time as a signal that an environment is in use (IDL-2).

### 6. The layout

One migration adds both columns to `environment`. An environment recorded
before it has neither, and shows none until it is attached or used again.
Older databases need not be supported before the first release, so this is
only what the migration does, and is not tested.

### 7. How it is shown

`status --all` shows each environment that no worktree has with its ID, its
last known path and how long ago it was used, such as `3 days ago`. In JSON,
`unmatched` becomes a list of objects:

```json
{"environment":"k3j9x2ab","last_known_path":"/home/me/app-login","last_used":"2026-12-18T10:04:00Z"}
```

`last_used` is RFC 3339 in UTC. Both are `null` when the server has none.

The server sends seconds, and the CLI turns them into text. No dependency is
added for it: the date comes from the well-known conversion of days to a civil
date, and the age is a subtraction.

`cleanup` names each environment it removed, with its last known path.

### 8. No hooks

`cleanup` is the way out when `detach` was not run. The worktree a hook would
run in is gone, and running it in the folder where `cleanup` was typed could
change another worktree. So `cleanup` runs no hooks, also once they exist. The
documentation of hooks will say that a destroy hook may not run, and that what
must be removed for certain belongs in an adapter.

### 9. Platforms

Nothing here differs between systems.

### 10. Tests

- **In `wtctl-registry`:** removing answers whether the environment was there;
  the last use is set when it is older than a minute and not otherwise; the
  path is kept.
- **Through the binary:** `cleanup` of a deleted worktree's environment and its
  port; outside a repository; in a linked worktree whose repository was
  deleted; `environment_attached` for the current worktree and for another one,
  with nothing removed; `environment_not_found` with the rest removed; the
  usage error without an ID; `status --all` with the last known path; and
  snapshots of the output.

## Risks / Trade-offs

- [A person removes the environment of a worktree that was only moved] → The
  worktree becomes `unknown`, and `attach` gives it a new environment. Its data
  and ports are lost, which ENV-11 allows.
- [The last known path is out of date] → It is called the last known path
  wherever it is shown, and nothing relies on it.
- [A destroy hook would have removed something outside wtctl's adapters] → It
  stays. The documentation of hooks says so.
