# Proposal

## Why

Many worktree tools, Claude Code and Codex among them, read a file `.worktreeinclude` that lists
the ignored files a new worktree needs. A project that has one should not have to write the same
list again for wtctl, and a project that keeps its list there can change tools without moving it.

This change belongs to phase 1.

## What Changes

- `wtctl attach` also copies what `.worktreeinclude` at the root of the repository selects.
- It is added to the `copy` of every namespace. Neither takes anything away from the other, and a
  project can use one, both or none.
- The file comes from the same place as the config in force, which is normally the base branch.
- The output of `attach` names `.worktreeinclude` as the source of what it selected.

### Out of scope

- A `.worktreeinclude` in another folder. The other tools read only the one at the root.
- A setting that turns the file off.
- Creating the file, or checking it in `wtctl validate`.

### Requirements delivered

- **CAC-5**, which this change adds to `docs/prd.md`. CFG-1 mentions the file too.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `copying`: a second source of patterns.

## Impact

- **Code:** `cli::copies` gets one more list, and `cli::config` says where the config in force came
  from.
- **Public interface:** the file, and the value `.worktreeinclude` for `from` in the output of
  `attach`.

## Depends on

- `add-copy`
