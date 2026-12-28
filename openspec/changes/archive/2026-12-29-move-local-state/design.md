# Design

## Context

`WORKTREE_FOLDER` in `wtctl-model` is `.wtctl`. `cli/folder.rs` writes `environment.json` and a `.gitignore` with `*` in
it, `cli/pool` adds `pool.json`, `pool.lock` and `worktrees`, and the orchestrator puts unfinished copies in `copies`.
`folder::remove` deletes the whole folder, unless something of the pool is there.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- No code of wtctl can delete or hide a file of the project in `.wtctl`.
- One place knows where the files of wtctl are.

**Non-Goals:**

- Reading the old place.

## Decisions

### 1. A folder inside `.wtctl`

Everything of wtctl moves to `.wtctl/local`, with a `.gitignore` in there that holds `*`. This was tried in a test
repository: git reports a file in `.wtctl/hooks`, and nothing of `local`.

*Alternative:* a `.gitignore` in `.wtctl` with `*` and `!hooks/`. The project cannot see or change that file, and each
further thing that a project may commit needs another version of it.

*Alternative:* a folder for hooks beside `.wtctl`, such as `wtctl-hooks`. It would be a second name of wtctl in the root
of every project.

### 2. Two names in the model

`WORKTREE_FOLDER` stays `.wtctl`. The rules that keep apps, env files and copies out of `.wtctl` go on using it.
`LOCAL_FOLDER` is `.wtctl/local`, and all code that writes uses that one.

### 3. Creating and removing

`create` makes `.wtctl` and then `local`, and refuses a link at either. When an `attach` fails before the worktree names its
environment, as when the check of a resource fails, it removes only the folders that it has made itself. When it fails after
that and no resource was created, the worktree is detached again with `remove`. That also removes a `.wtctl/local` or an empty
`.wtctl` that was there before, and never a file of the project.

`remove` works on `local` as it does on `.wtctl` today, with the same exceptions for the pool. After that it removes `.wtctl` with
a call that fails for a folder that is not empty, and ignores that failure. It never lists what is in `.wtctl`, so there is no moment
in which a new file of the project could be deleted.

### 4. No move of what is there

There has been no release. Code that moves the old files would have to deal with a worktree that is leased, one that is
being copied and a `.gitignore` that hides the hooks, and would be deleted before 1.0. The proposal says what to do by
hand.

An environment that somebody forgot shows up in `wtctl status --all` without a worktree, and `wtctl cleanup` removes it.

### 5. Platforms

There is nothing here that differs between Linux and macOS. The path of a worktree of the pool gets six characters longer.
No socket is in there, so no limit on the length of a path comes closer.

### 6. Tests

The tests of `cli/folder.rs` and those that name a path in `.wtctl` change. New ones cover a file of the project that survives `detach`
and a failed `attach`, and a link at `.wtctl/local`.

## Risks / Trade-offs

- [An old `.wtctl/.gitignore` stays in a worktree and hides the hooks from git] → The proposal names it, and `wtctl
  validate` reports hooks that git ignores, from `add-create-hooks` on.
- [`git clean -ffdx` in the main checkout still deletes the worktrees of the pool] → As before. The README says so.
