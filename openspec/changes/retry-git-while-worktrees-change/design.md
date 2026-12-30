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

The messages were `failed to read '<path>/locked'`, `failed to read <path>/commondir` and `Invalid path '<path>'`. Each path is in
`.git/worktrees`, or is that folder itself, which git removes with the last worktree.

`worktree add` can also fail with `could not create directory of '<path>'` or `could not create leading directories of '<path>'`, when
that folder is removed at the same moment. The source of git 2.53 shows that all of this comes before `worktree add` has made anything.
Git 2.39 and 2.45 have the same words in their source.

wtctl runs git with `LC_ALL=C`, and tells some failures apart by their words already.

`lease` does not report every one of these. When `branch -D` fails after a lease that could not be finished, the new branch stays.

## Goals / Non-Goals

**Goals:**

- A command does not fail because another worktree is added or removed at that moment.

**Non-Goals:**

- Protecting other tools that run git at the same time.

## Decisions

### 1. The git command is run again

`git_in` in `src/cli/git/mod.rs` runs every git command of the CLI. It looks at a failure, and runs the command again when git met
a worktree that was being added or removed. So no caller has to know about it, and none can be forgotten.

*Alternatives:*

- *A lock that every wtctl command takes.* It would not cover git itself or the tools that run agents, which add worktrees as well. And
  `lease` would have to wait, which the spec rules out without a maximum.
- *Reading `.git/worktrees` without git.* How git stores this is its own matter.
- *Retrying only in `lease`.* `status`, `suspend` and `cleanup` list the worktrees too.

### 2. Only this failure

Git has to exit with status 128, as it does whenever it gives up. A line of the error has to start with `fatal: ` and the words of one of
these messages, and to name a folder `worktrees` or a path in it. Any other failure is reported at once.

This is so strict because a `post-checkout` hook can print the same words, with a path in the pool, whose folder is called `worktrees`
too. Git has created the branch by then, and a second run would hide the words of the hook. When a hook fails, `switch` exits with 1, and
`worktree add` with the status of the hook. And `lease` tries a branch in one free worktree after the other, which would become slow if
each refusal was tried again.

### 3. For up to a second, with 20 ms in between

The moment is far shorter than one pause. The limit is there for an entry that stays broken, as after a crash, and for a machine under
load.

### 4. Platforms

It is the same on Linux and macOS, and needs nothing that only Unix has. A path in a message of git has `/` on Windows too.

### 5. Tests

One test through the binary. It adds an entry whose `commondir` is empty, which git cannot read. A program in place of git runs the real
one, and removes the entry once git has failed. So the test does not depend on time. Without the change, the command fails. An entry that
stays broken is checked by hand. The test with a hook of the repository that fails also checks that the words of the hook are reported.

`leases_at_once_keep_to_the_maximum` stays as it is, and is run many times.

## Risks / Trade-offs

- [Another version of git can word these messages differently] → The command fails as today, and is not worse off.
- [`git worktree prune`, which `git gc` runs too, can take the entry of a new worktree for a stale one. Git then says `could not open
  '<path>/gitdir' for writing`] → It is reported at once, as today. Git can have deleted the folder of the new worktree by then, so
  another `lease` can have taken the name, and a second run would be about its worktree.
- [A `post-checkout` hook can run git, meet the same race while a new worktree is created, and exit with the 128 of git] → The second run
  of `worktree add` fails because the worktree is there already, and hides the words of the hook. `lease` still fails, and leaves nothing
  behind.
