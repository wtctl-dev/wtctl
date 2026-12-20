# Design

## Context

Commands read the config from the files of the worktree they are run in.
`wtctl-config` applies its rules to text and does not care where the text comes
from, since `add-config-includes`. `.wtctl/environment.json` holds the ID of
the environment and the number of the file itself.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Two worktrees of a project never follow different configs unless somebody
  asked for it, and then `status` shows it.
- A person who sees an unexpected value can find out which file it came from.

**Non-Goals:**

- Being up to date with the remote. That is what `git fetch` and `git pull`
  are for.

## Decisions

### 1. The base branch decides

```
 a file chosen with `attach --config`?     --yes-->  that file, on the disk
        | no
 find the base branch (see 2)
        |
 does it have a root config?               --yes-->  that one, through git
        | no
 does the worktree have one?               --yes-->  that one, on the disk
        | no
 config_not_found
```

| Alternative | Why not |
| --- | --- |
| The files of the worktree | Each branch has its own. An agent on an old branch works with old settings or with none, and the project has no one config. |
| The files of the main checkout | They change with the branch that is checked out there, and with every edit that is saved. A bare repository has no main checkout. |
| A copy on the server, which a command updates | It would be a second source beside git. Somebody would have to run the command after every merge, on every machine. |

The committed version also means that nobody sees a half-edited file of
somebody else, and that a change to the config goes through the same review as
any other change. That will matter more with hooks, which run on their own.

The last step lets a new project work before its config is merged. It ends by
itself once the base branch has a config.

The price is that an edit has no effect until it is committed on the base
branch. This also holds in a worktree that has the base branch checked out. An
exception for that worktree was considered. It would make the one worktree
where configs are often edited behave differently from all others. Instead,
`validate` says which config is in force, and `--config` is the way to try an
edit.

### 2. Finding the base branch

The name of the base branch is in the config, and the config is on the base
branch. The way out is the config in the worktree, of which only `base_branch`
is used. If the worktree has no config, the name is the one `wtctl init` would
choose: the default branch of `origin`, or `main`.

The worktree's config may be half edited. If wtctl fell back to the default
then, a command would quietly use the config of another branch. So a name that
was read before the error counts, and without one the command stops. The price
is that a file with a conflict in it can stop the commands in that worktree.

The `base_branch` in the config that is found there plays no part. The search
ends after one step.

A branch in the repository comes before the one on `origin`. It is the one a
person sees and commits to, and a project without a remote has no other. When
it is behind, `git pull` brings the new config, as it does for code.

### 3. Reading from a branch

| Question | Command |
| --- | --- |
| Which configs are there | `git ls-tree --full-tree <reference> <paths>` |
| What is in one | `git cat-file blob <object>` |

`<paths>` holds the three names a config can have, for the root first and then
for each included folder. So there are two rounds, whatever the number of
folders, and one `cat-file` for each config. The objects that `ls-tree` names
are used, so that a commit in between does not mix two versions: the reference
is turned into a commit once, at the start.

In a clone that was made with `--filter`, git would fetch a missing file from
the remote. `GIT_NO_LAZY_FETCH` keeps it from that, and the error says how to
get the file. Git before 2.44 does not know this variable.

An entry that is a symbolic link is refused as a problem of the config. Git
would give the path it leads to in place of the content. `validate` refuses
such a file in the worktree too, so that this shows before it is committed.

Both commands were tried from a folder below the root. `cat-file` and `ls-tree`
belong to git's stable plumbing.

### 4. The chosen file

`environment.json` gains an optional field:

```json
{"id": "k7m2x9qd", "inode": 12039087, "config": "wtctl.yaml"}
```

The path is relative to the root when the file is in the worktree, so it
survives a move, and absolute otherwise. To change it, wtctl writes the whole
file anew, in the way it was first written, with the same ID and the number of
the new file.

*Alternative:* a file of its own in `.wtctl`. The choice could then be copied
or left behind without the environment it belongs to.

A copy of a worktree that is attached with `--override` starts without a
choice, because its `environment.json` is written anew. When the server no
longer knows the environment, the choice is kept, also by the next `attach`:
nobody asked for another config.

The flag is on `attach` only. If `env` and `exec` had it too, it would have to
be repeated for every command, and one that was forgotten would silently run
with other values.

### 5. Order in `attach`

With `--config`, the file is read and checked before anything is written or
the server is asked. In a worktree that is attached and without a flag,
`attach` reads no config, as before.

### 6. When `validate` says that two configs differ

It compares what they mean to wtctl, and not their text. So a comment that was
edited is no difference, and neither is another kind of line break. A config on
the base branch that breaks a rule always differs.

### 7. `init` when the base branch has a config

On a branch from before the config, the worktree has none, but the project
does. A new one would have a second project ID, and would be in conflict with
the first when the branch is merged. So `init` also looks on the base branch
that the other commands would ask, and on the one that `--base-branch` names.
Whether the config there is valid does not matter: it has to be mended, not
joined by another.

### 8. Platforms

Nothing here depends on the operating system. Git gives paths with `/`
everywhere.

### 9. Tests

Through the binary, in repositories with several worktrees: the scenarios of
the specs. `origin` is a second repository in the sandbox.

## Risks / Trade-offs

- [Somebody edits `wtctl.yaml`, runs `env` and sees the old value] → The most
  likely surprise of this change. `validate` says which config is in force, and
  the comment at the top of a new config says when a change takes effect.
- [A branch adds an app, and its namespace does not exist until it is merged]
  → The error in that folder names the base branch and `attach --config`.
- [A branch needs a new variable, and its worktree does not get it] → The same
  way out. Code and config of a branch can differ until it is merged, and that
  is the price of CFG-5.
- [The local base branch is months old] → The config is too, as is every file
  on that branch. `validate` names the branch.
- [A clone holds neither the base branch nor `origin`'s] → The worktree's own
  files are used, as in a new project.
- [An included folder is a submodule] → Its config is not in the commit of the
  project, so it counts as missing. The app can be declared with `namespaces`.
- [Every command asks git a few more questions] → Each takes a few
  milliseconds.

## Open Questions

None.
