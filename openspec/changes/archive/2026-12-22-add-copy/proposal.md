# Proposal

## Why

A new worktree has only what git tracks. It lacks the local files that an app needs, such as
`.env`, and the caches that make a build fast, such as `node_modules`. This change lets a
project list them, and `wtctl attach` brings them over from the main checkout.

This change belongs to phase 1.

## What Changes

- A namespace can declare `copy`, a list of patterns with the syntax of `.gitignore`. They
  start at the folder of the namespace.
- `wtctl attach` copies what the patterns select, as long as git ignores it and the worktree
  does not have it yet. A folder that is selected as a whole is one item: if the worktree has
  it, nothing in it is touched.
- It clones the data where the filesystem can, so that a copy takes almost no space, and makes
  a full copy where it cannot. The output says which it was.
- Something that cannot be copied is a warning, and `attach` succeeds all the same.
- `wtctl validate` and `wtctl schema` know `copy`.

### Out of scope

- The file `.worktreeinclude`: `add-worktreeinclude`.
- An option to copy something only where it can be cloned.
- Copying again what the worktree already has, and removing copies. `detach` leaves them, as
  they belong to the worktree and not to its environment.
- Links to one shared folder in place of copies (CAC-3).
- Detecting a cache that does not work in another folder, such as Python's `.venv`. The
  schema says so.

### Requirements delivered

- **CAC-1**, **CAC-2**, **CAC-3** and **CAC-4**.
- **CFG-1**, **CFG-7** and **CFG-8**, for files to copy and cache directories.

This change also corrects `docs/prd.md`: CAC-1 and CAC-4 say that only what git ignores is
copied, and that whatever the worktree has is kept. Section 9 names the caches that hold
absolute paths.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `copying`: what `attach` brings over from the main checkout, how, and what it reports.

### Modified Capabilities

- `project-config`: the setting `copy`.
- `environments`: `attach` in an attached worktree also copies what is missing, and its
  warnings can be about copies.

## Impact

- **Code:** `wtctl-config` reads the patterns. `cli::git` finds what they select. A new module
  `orchestrator::copying` copies it, and `wtctl-platform` clones a file. `wtctl-exec` can run a
  program in a folder with input.
- **Public interface:** `copy` in the config, and `copies` in the output of `attach`.
- **Dependencies:** none are new. `rustix` gets its feature `fs` in `wtctl-platform`.

## Depends on

None
