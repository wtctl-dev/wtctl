# Design

## Context

Tried with git 2.53 on Linux, while three other processes added and removed worktrees without a pause:

| Git command | Failed |
| --- | --- |
| `worktree list` | 36 of 10,982 |
| `branch -D` | 16 of 5,019 |
| `worktree add` | 0 of 883 |
| `switch -c`, `switch --detach`, `status`, `rev-parse`, `for-each-ref`, `rev-list` | 0 |

With an entry that is broken on purpose, `worktree add` and `switch` to a branch that exists fail too. All four commands failed before
they had changed anything.

The messages were `failed to read '<path>/locked'`, `failed to read <path>/commondir` and `Invalid path '<path>'`, where each path is in
`.git/worktrees`. wtctl runs git with `LC_ALL=C`, and tells some failures apart by their words already.

`lease` does not report every one of these. When `branch -D` fails after a lease that could not be finished, the new branch stays.

## Goals / Non-Goals

**Goals:**

- A command does not fail because another worktree is added or removed at that moment.

**Non-Goals:**

- Protecting other tools that run git at the same time.

## Decisions

### 1. The git command is run again

`git_in` in `src/cli/git/mod.rs` runs every git command of the CLI. It looks at a failure, and runs the command again when git could not
read the entry of a worktree. So no caller has to know about it, and none can be forgotten.

*Alternatives:*

- *A lock that every wtctl command takes.* It would not cover git itself or the tools that run agents, which add worktrees as well. And
  `lease` would have to wait, which the spec rules out without a maximum.
- *Reading `.git/worktrees` without git.* How git stores this is its own matter.
- *Retrying only in `lease`.* `status`, `suspend` and `cleanup` list the worktrees too.

### 2. Only this failure

Git has to say `failed to read` or `Invalid path`, and name a path in the folder `worktrees` of the repository. Any other failure is
reported at once. `lease` tries a branch in one free worktree after the other, and would become slow if each refusal was tried again.

### 3. For up to a second, with 20 ms in between

The moment is far shorter than one pause. The limit is there for an entry that stays broken, as after a crash, and for a machine under
load.

### 4. Platforms

It is the same on Linux and macOS, and needs nothing that only Unix has. A path in a message of git has `/` on Windows too.

### 5. Tests

One test through the binary. It adds an entry whose `commondir` is empty, which git cannot read, and removes it while `wtctl lease` runs.
Without the change, the command fails. An entry that stays broken is checked by hand.

`leases_at_once_keep_to_the_maximum` stays as it is, and is run many times.

## Risks / Trade-offs

- [Another version of git can word these messages differently] → The command fails as today, and is not worse off.
- [A git command that has changed something before it fails is run again] → None did when tried. If one does, the second run reports
  what is in its way, and the command fails with that.
