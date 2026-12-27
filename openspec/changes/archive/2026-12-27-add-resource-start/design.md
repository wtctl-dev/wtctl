# Design

## Context

An adapter can `check`, `plan`, `create`, `renew` and `remove`. `attach` compares the settings of each
resource with those that it was created with, and calls an adapter only when something is to be done. The
resource is known by its record, which has to be enough to remove it without a worktree.

`docs/design/resources.md` names the open point: a container can be stopped while the registry says that it
is ready, and something has to start it again.

## Goals / Non-Goals

**Goals:**

- After `attach` has succeeded, every resource runs.
- An adapter can use files of the worktree, and still removes a resource without one.

**Non-Goals:**

- Watching resources. wtctl looks at them only in `attach`.

## Decisions

### 1. An operation of its own

The trait gets `start`, with the record and the values. It makes sure that a resource that is there runs,
and keeps its data. Without an implementation it does nothing, which is what `postgres` needs.

`attach` calls it for every resource that it keeps and that is ready, at its place in the order. So what a
resource uses runs before it. One that `attach` has just created, finished or renewed is running already.

*Alternative:* calling `create` again, which can be repeated. For `postgres` this would set the password and
connect on every `attach`. It would also mix up two promises: `create` may start from nothing, and `start` may
not hide that the data is gone. It fails then, and `detach` and `attach` start afresh.

*Alternative:* asking the adapter first whether the resource runs. The adapter has to ask its tool in both
cases, and the state can change between the two calls.

### 2. The state does not change

A resource that has stopped is still ready: it is there, with its data and its values. When `start` fails,
its record stays as it is. Marking it as unfinished would make the next `attach` call `create`.

`start` says whether it changed anything. If it did, `attach` looks whether the record is still there. If another
command has removed the environment meanwhile, `start` can have brought back a part of the resource, so `attach`
removes it, as after `create`. It only reads the record: calling the resource ready once more would hide that `rotate`
has called it unfinished since.

If `start` changed nothing, `attach` does not look. The record can also be missing because another `attach` is creating
the resource anew. The new one has the same name, so removing the old one would delete it.

### 3. The folder

`check`, `plan`, `create`, `renew` and `start` get the folder of the namespace in the worktree, as an absolute
path. The orchestrator joins the root of the worktree and the path of the namespace in the config in force.
Both `attach` and `rotate` have these. `remove`, `outputs` and `describe` do not get it, so the compiler
prevents an adapter from needing it there.

The path is not in the record. A worktree can be moved, and the server never relies on a path.

`rotate` also renews resources that the config no longer has. When their namespace is gone too, there is no folder.
`rotate` then stops before it replaces anything, and names `attach`, which removes such a resource. This goes for every
kind, also for `postgres`, which does not use the folder: the core never asks which adapter it has.

*Alternative:* running each tool in that folder without a word. Then an adapter would depend on something that its
interface does not show.

### 4. Platforms

There is nothing here that differs between Linux and macOS.

### 5. Tests

The fake adapter of the orchestrator can stop a resource, and fail to start one. It also reads a file in the
folder, for the tests about a worktree that was moved or deleted.

## Risks / Trade-offs

- [`attach` takes longer, because it asks the tool each time] → Only for kinds that can stop.
- [Two runs of `attach` with different settings: one starts a stopped resource while the other creates it anew, and the
  first removes the new one] → Accepted, as for `create`. It needs a config that is changed between the two.
- [A new resource that uses a stopped one is checked before that one is started] → It can fail only when it
  connects in its check, as `postgres` does. Databases on a server of wtctl come with `add-nested-resources`.
