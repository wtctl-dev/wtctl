# Design

## Context

Every command so far is about wtctl itself or its server. This is the first
one that works on a repository, so it brings in what later ones share: asking
git about the worktree, and IDs.

`docs/constitution/rust.md` reserves `wtctl-config` for reading and validating
the project config, and lets it depend on `wtctl-model` only. Programs are
started through `wtctl-exec`, which so far has `run`, for a program whose
output nobody reads.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Every worktree of a project leads to the same project ID, with nothing
  written anywhere but in a file the user sees and commits.
- A wrong base branch shows at `init`, where it is easy to correct.

**Non-Goals:**

- Parsing YAML. `init` writes the file and never reads one.

## Decisions

### 1. The project ID is in the config

```yaml
# The config of wtctl, https://wtctl.dev. Commit this file.

# Identifies this project to wtctl. Do not change it.
project: w8n3r6ty

# The branch that new work starts from.
base_branch: "main"
```

The file is committed, so every worktree gets the ID from git, and a person
can see it.

Clones and copies of a repository share the ID, and so count as one project.
That is harmless, because each environment has an ID of its own. It does mean
that wtctl can never conclude from inside one clone that an environment of the
project is no longer in use.

*Alternatives:*

- *An ID in the repository's `.git` folder.* It would tell two clones apart,
  but it is hidden from the user, and wtctl keeps out of `.git`.
- *The path of the main checkout.* It changes when the folder is moved, and a
  bare repository has no main checkout.

### 2. The form of an ID

An ID is eight characters from `a` to `z` and `0` to `9`, and the first is a
letter. `add-environments` uses the same form for environments, where the ID
becomes part of the names of databases and Compose projects. Hence the form:
short, because Postgres cuts a name at 63 bytes; lower case, because some of
these names ignore case or forbid capitals; and a letter first, so that no
tool takes it for a number.

There are 2 * 10^12 of them, so two random ones are the same only by a freak
chance. `init` has nothing to compare a project ID with, and does not check.

The type and the rule that makes an ID out of random bytes are in
`wtctl-model`, which does no I/O. The caller gets the bytes from `getrandom`.

### 3. Git is asked through its own program

| Question | Command |
| --- | --- |
| The root of the worktree | `git rev-parse --show-toplevel` |
| The default branch of `origin` | `git symbolic-ref --quiet refs/remotes/origin/HEAD` |
| Which branches exist, and whether there are commits | `git for-each-ref --format=%(refname)`, which prints nothing when there are none |
| The current branch, when there are no commits | `git symbolic-ref --quiet --short HEAD` |

Git is asked for all branches, and not for the one by its name. It would look
for a file then, and find `main` for `Main` on a file system that ignores
case, as on macOS.

That the current branch has no commits does not mean that the repository has
none. After `git init` and a first `git fetch`, they are on the branches of
`origin`, and a current branch `main` that nobody uses must not count as
existing. Hence the question whether there are commits.

`HEAD` is never taken for a branch, although `refs/remotes/origin/HEAD`
exists.

The commands run in the current folder, through a new function in
`wtctl-exec` that returns the exit status and what the program wrote on both
outputs. Two things are set for them:

- `LC_ALL=C`, because git tells "there is no repository here" from other
  failures only in words. `not a git repository (or any` and `must be run in a
  work tree` become `not_in_worktree`, and anything else unexpected
  `git_failed`. That includes `not a git repository: <path>`, which git says in
  a linked worktree that has lost its repository.
- `GIT_DIR`, `GIT_WORK_TREE` and `GIT_COMMON_DIR` are removed. Git sets them
  for its hooks, and they would override the current folder.

The code is a module of `src/cli/`. The server never needs it.

*Alternative:* a git library. It would be a large dependency for a few
questions, and could disagree with the git the user runs.

### 4. The order of the checks

```
 root of the worktree?         --no-->  not_in_worktree / git_failed
        | yes
 a config at the root?         --yes->  no flag: succeed, "already there"
        | no                            flag:    config_exists
 choose the base branch
        |
 does that branch exist?       --no-->  base_branch_not_found
        | yes
 write wtctl.yaml
```

### 5. Writing the file

The file is opened so that it fails if the file exists, which also settles two
`init` at once. The content is flushed to the disk, because some file systems,
such as NFS, report a full disk only then. If writing or flushing fails, the
file is removed.

`base_branch` is always written in double quotes, with `"` and `\` escaped. A
branch can be called `on` or `1.0`, which YAML would not read as text, and a
name can hold characters such as `#` and `{`. An ID needs no quotes: it
starts with a letter, and no word that YAML treats in a special way has eight
letters.

### 6. Dependencies

| Crate | What it is for | Why wtctl does not do it itself |
| --- | --- | --- |
| `getrandom` | Random bytes from the operating system | The standard library offers none, and the way to get them differs between systems. `tempfile` already brings it in for the tests. |

### 7. Platforms

Nothing here depends on the operating system. Linux, macOS and native Windows
run the same git commands.

### 8. Tests

- **In `wtctl-model`:** any random bytes give an ID of the right form.
- **In `wtctl-config`:** a branch name with a quote and a `#` is written so
  that the line is valid YAML. The test compares the text.
- **Through the binary**, in repositories that the test creates in a temporary
  folder: the scenarios of the specs.

The tests need `git`, as building from a clone does. They set
`GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM` to an empty file and pass an
identity, so that the settings of the person who runs them play no part.

## Risks / Trade-offs

- [A project that starts from a template or a fork gets its ID, and counts as
  the same project] → The comment in the file says what the ID is. The
  documentation will say to remove the file and run `init` again in a project
  made from a template.
- [Somebody runs `init` on two branches, or on a branch from before the config]
  → `init` does not look at other branches, so each gets a config with an ID of
  its own. Both files have the same name, so git reports a conflict when they
  meet, and a person keeps one ID.
- [Git does not know the default branch of `origin`, for example when the
  remote was added by hand] → `init` uses `main`, says so, and fails if there
  is no such branch.

## Open Questions

None.
