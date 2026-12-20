# Design

## Context

With `add-init` in place, a worktree has a config with a project ID, and the
CLI can ask git about the worktree. The server has a database without
tables, and answers two requests, `status` and `stop`.

Folders are renamed, moved, copied and deleted while no wtctl is running. The
server cannot see any of it, so it must not rely on where a worktree is.

Nothing happens on its own: only a command that a person or an agent runs
changes anything.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A worktree is recognised by what it holds, not by where it is.
- Whatever a command does in a copy, the original keeps its environment.
- A command that is killed leaves something that is visible and harmless.
- Everything wtctl keeps in a repository is in two places the user can see:
  the config and `.wtctl`.

**Non-Goals:**

- Finding out that a worktree was deleted. `status --all` shows environments
  without a worktree, and a person decides.

## Decisions

### 1. What is kept where

```
 worktree                                 server
 +------------------------------+         +---------------------------+
 | wtctl.yaml                   |         | environment               |
 |   project: w8n3r6ty    ------+--(1)--->|   id       k7m2x9qd       |
 | .wtctl/                      |         |   project  w8n3r6ty       |
 |   .gitignore         *       |         |   attempt  (see 4)        |
 |   environment.json     <-----+--(2)----|                           |
 |     id, inode                |         +---------------------------+
 +------------------------------+
```

The folder says that the worktree is attached, and the server confirms it.
Later changes put their own files beside `environment.json`.

The `.gitignore` inside the folder holds `*`, which makes git ignore the
folder and the file itself. Nobody has to edit the project's `.gitignore`. Git
also removes a worktree that holds only ignored files without `--force`, so
`git worktree remove` works as before.

*Alternatives:*

- *The ID in git's private folder for the worktree.* It survives `git clean
  -fdx`, but it is hidden, and a linked worktree shares that folder with its
  copy. wtctl keeps out of `.git`.
- *The path on the server.* It changes without the server knowing, and a path
  that is gone can mean deleted or moved. A wrong guess would remove an
  environment that is in use.

### 2. Telling a copy from the original

`environment.json` holds the number the filesystem gave to this very file:

```json
{"id": "k7m2x9qd", "inode": 12039087}
```

Renaming or moving a folder keeps the number of every file in it. Copying
makes new files with new numbers. So the file belongs to this worktree only
if its own number is the one written in it.

To write it, wtctl creates a file under another name in `.wtctl`, reads its
number, writes the content, and renames the file to `environment.json`. The
number stays the same, and a reader never sees half a file.

This was tried on Linux: the number was kept by the rename of the file and of
the worktree, and differed after `cp -a`.

What the check cannot tell:

| Case | What wtctl does |
| --- | --- |
| A worktree moved to another filesystem, or restored from a backup | It looks like a copy. `attach` stops, and `--override` gives it a new environment. |
| A copy made of hard links, or a snapshot of a whole filesystem | It looks like the original, and both use one environment. |
| A filesystem without stable numbers, such as FAT or some network drives | A worktree can look like a copy. |

The number never leaves the worktree, and the server does not know it.

*Alternative:* asking whether another folder holds the same ID. That needs
the other folder's path.

### 3. The state of a worktree

All commands use one function that finds the state:

```
 environment.json there and readable?   --no-->   not attached
        | yes
 its number is the one in it?           --no-->   copied
        | yes
 the server knows the ID?               --no-->   unknown
        | yes
 attached
```

| State | `attach` | `attach --override` | `detach` |
| --- | --- | --- | --- |
| not attached | new environment | new environment | removes a leftover folder |
| copied | `worktree_copied` | new environment | `worktree_copied` |
| unknown | new environment | new environment | removes the folder |
| attached | nothing | nothing | removes both |

`--override` does nothing in an attached worktree. Run by mistake there, it
would otherwise replace an environment that works with an empty one.

The state is found before the config is read, and only `attach` with a new
environment and `status --all` read it. So a worktree can be detached on a
branch that has no config.

### 4. Attaching

1. Find the state, and read the project ID from the config.
2. Create `.wtctl` with its `.gitignore`.
3. Ask the server for an environment. The server records it and answers with
   the ID.
4. Write `environment.json`.

When step 3 fails, `attach` removes the folder if it created it. Step 2 comes
before step 3 so that a worktree that cannot be written to does not leave an
environment on the server.

A command killed between steps 3 and 4 leaves an environment that no worktree
has. It holds nothing, and `status --all` lists it. Running `attach` again
creates another one.

The CLI sends a request again when the connection is reset, and the server may
have done the work by then. So that the request is safe to repeat, the CLI
makes up 16 random bytes for each `attach`, and the server keeps them with the
environment as `attempt`. When a request comes with an attempt it has seen, it
answers with the same ID.

### 5. Detaching

The server removes the environment first, and the CLI then deletes the
folder. A command killed in between leaves a folder whose ID the server does
not know, which is the state "unknown", and running `detach` again finishes
the work. In the other order, it would leave an environment without a
worktree.

Later changes remove the resources of the environment before both.

### 6. Requests

| Request | Holds | The server |
| --- | --- | --- |
| `create_environment` | project, attempt | records an environment, and answers with its ID |
| `find_environment` | environment | answers with the ID if it knows it |
| `list_environments` | project | answers with the IDs of the project |
| `remove_environment` | environment | removes it if it is there |

The `ok` of a reply gains one field, `environments`, a list of IDs. It serves
all four. A new error kind, `database_failed`, says that the server could not
use its database. The reason is in the server's log.

The server makes an ID from random bytes, and tries again when the database
already has it.

### 7. The first table

```sql
CREATE TABLE environment (
    id TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    attempt TEXT NOT NULL UNIQUE
) STRICT;
```

It is the second step of the layout, so the layout version becomes 2. There is
no table of projects, because a project is nothing but its ID so far.

### 8. Status

`status` finds the state of the current worktree. `status --all` takes the
worktrees from `git worktree list --porcelain`, leaves out a bare repository
and every entry whose folder is gone, adds the current worktree if git did not
list it, and finds the state of each. It asks the server once, for all the
environments of the project. Those that no worktree has are `unmatched`.

```
$ wtctl status
/work/app-fix (fix/login) is attached to environment k7m2x9qd

$ wtctl status --all
  WORKTREE          BRANCH       ENVIRONMENT
* /work/app         development  p3c8w5rt
  /work/app-fix     fix/login    k7m2x9qd
  /work/app-search  search       not attached
  no worktree here  -            h6v4n2bz
```

The name is `unmatched`, and not "leftover", because such an environment can
be in use:

- by a worktree of another clone, which has the same project ID;
- by a copy of a linked worktree. Git takes the copy for the original and
  never lists it.

This is why nothing may remove these on its own. `wtctl cleanup` will remove
the ones that a person names.

`--porcelain` is used without `-z`, which git has only since version 2.36. A
worktree whose path holds a line break is therefore not listed correctly.

### 9. Reading the config

`wtctl-config` gains a function that finds the one config in a folder and
returns what is in it. It ignores settings it does not know, because a branch
can hold a config from another version of wtctl. `wtctl validate` will be the
strict check.

### 10. Dependencies

| Crate | What it is for | Why wtctl does not do it itself |
| --- | --- | --- |
| `serde-saphyr`, reading only | The project config | YAML is a large format. The usual crate, `serde_yaml`, is no longer maintained. This one is, works with `serde`, which wtctl uses already, and reports the line of an error. |

`wtctl-registry` also gets `getrandom`, which `add-init` brings in.

### 11. Platforms

The number of a file is the inode on Linux and macOS, and comes from a new
function in `wtctl-platform`. Both systems keep it through a rename. This is
confirmed on Linux only.

Native Windows has no inode. NTFS gives each file an ID that behaves the same
way, so the function can return that there.

### 12. Tests

- **In `wtctl-registry`:** the same attempt gives the same ID, and removing an
  environment twice succeeds.
- **In `wtctl-config`:** a file that cannot be understood gives an error that
  names the line.
- **Through the binary**, with a server and repositories of the test's own:
  the scenarios of the specs. The sandbox of `tests/server.rs` moves to a
  module that both test files use, and puts a link to `git` in its `PATH`.

## Risks / Trade-offs

- [Deleting `.wtctl`, also with `git clean -fdx`, cuts the worktree off from
  its environment] → `attach` gives it a new one, and the old one is listed as
  `unmatched`. The data in an environment is disposable.
- [Environments of deleted worktrees pile up] → They hold nothing yet.
  `wtctl cleanup` comes before or with the first resource that costs
  something.
- [Two `attach` in one worktree at the same moment] → The file of the second
  one to write it counts, and the other environment is `unmatched`.
- [Somebody changes the project ID in the config] → The worktrees that are
  attached stay attached and can be detached, but `status --all` shows them as
  `unknown`, because it asks for the environments of the new ID.
- [Somebody adds `.wtctl` to git by force] → Every new worktree then starts
  with a file that has the wrong number, so `attach` stops and treats it as a
  copy.

## Open Questions

None.
