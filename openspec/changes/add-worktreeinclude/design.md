# Design

## Context

`add-copy` finds the items of any number of pattern lists, each by itself, and joins them. A list
goes to git as a file, with patterns that start at the root of the repository. `.worktreeinclude` is
such a file already.

## Goals / Non-Goals

**Goals:**

- The file means to wtctl what it means to the other tools: the syntax of `.gitignore`, and only what
  git ignores.

**Non-Goals:**

- Matching the differences between those tools. They have no common specification.

## Decisions

### 1. One more list

The text of the file is handed to git as it is, comments included. wtctl does not parse it, so it
needs no rules of its own for it. The list comes before those of the namespaces, so an item that both
select is reported as from `.worktreeinclude`.

A namespace name cannot hold a dot, so `from` cannot be mistaken for one.

### 2. Added up, and not one in place of the other

| Both are there | Effect |
| --- | --- |
| Added up | Each works as if it were alone |
| `.worktreeinclude` counts | `copy` stops working when somebody adds the file for another tool |
| `copy` counts | The file stops working when somebody adds a cache to one namespace |

There is a reason to use both. Claude Code copies what the file selects in full, also where the
filesystem could clone it. So a large cache is better off in `copy`, and small local files in the
file that every tool reads.

### 3. Where it is read

`config::in_force` says whether the config came from the base branch or from the disk. With the
branch, `git::files` reads the file from the very same commit. Otherwise it is read at the root of the
worktree, also when `--config` names a file elsewhere. So both lists always belong together, and
every worktree that follows the base branch gets the same files.

*Alternative:* the file in the worktree, always. An old branch might not have it, and two worktrees
would get different files.

### 4. A file that cannot be read

It becomes a warning named `.worktreeinclude`, as with every other problem of copying. A symbolic link
is one of them, since git has only the path it leads to. The lists of the namespaces still count.

### 5. Platforms

Nothing here differs between Linux and macOS, or would on Windows.

## Risks / Trade-offs

- [Somebody edits the file and nothing happens until it is on the base branch] → It is the same with
  the config. `wtctl attach --config wtctl.yaml` uses both from the worktree.
- [A project has a cache in the file, and `attach` now makes a full copy on ext4] → The other tools do
  the same with it. The output names the file as the source.
