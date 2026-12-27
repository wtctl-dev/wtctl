# Design

## Context

`cli::attach::set_up` makes the values of the variables, checks the resources, sets them up, copies, and
writes the env files. Copying came after the resources so that a failed `attach` leaves nothing in the
worktree. No resource needed a file of the worktree then.

## Goals / Non-Goals

**Goals:**

- A resource finds the copied files when it is created.

**Non-Goals:**

- Undoing copies when `attach` fails. Only `lease` does, when it gives the worktree back.

## Decisions

### 1. Between the check and the set-up

The order becomes: values, check, copy, set up, env files.

The check stays first, because it finds the most common mistake, a missing program, and nothing is left
behind then. An adapter can therefore not count on copied files in its check, only when it plans and
creates.

*Alternative:* copying before the check. A project with a large cache would then wait for the copy only to
hear that `psql` is missing.

### 2. Copies stay

A failed `attach` leaves the copies. The worktree would get them anyway, `attach` never overwrites what is
there, and the next run finds them. Removing them would need to know which of them the developer has changed
since.

This also goes for a worktree that is not attached in the end, because a resource failed before it was
recorded.

`lease` is the exception. When it gives such a worktree back to the pool, it removes what it has copied. The
branch may not ignore a file that the main checkout ignores. The copy would count as unfinished work then, the
worktree would not be handed out again, and each attempt would leave one more behind. Nobody has worked in the
worktree since, so no change of a developer is lost. What the worktree had before was never overwritten, and
stays as it is. When a copy cannot be removed, the failure of `lease` stays the one that is reported, and
`status` shows the worktree as unfinished if git does not ignore the copy.

### 3. Warnings of a failed command

A failure already carries the warnings about resources that were removed. The warnings about copying are
added to them.

### 4. Platforms

Nothing here differs between Linux and macOS. On ext4, where copying takes long, the developer now waits
for it before the resources and not after them.

## Risks / Trade-offs

- [A copied `.env` that wtctl also writes has the values of the main checkout until `attach` ends] →
  `add-compose` gives Compose the values of wtctl in another way, which counts more than the file.
