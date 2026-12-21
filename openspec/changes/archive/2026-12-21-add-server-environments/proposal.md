# Proposal

## Why

`wtctl cleanup` removes an environment by its ID, from any folder. To find the
ID, a person runs `wtctl status --all`, which shows only the project of the
folder it is run in. When a whole clone was deleted and no other clone holds
its config, no folder shows the clone's environments, and they stay until
phase 4 releases them, with their ports and later their databases.

This change belongs to phase 1.

## What Changes

- `wtctl server environments` lists every environment the server knows, of
  every project, with its project ID, its last known path and its last use.
- The human form ends by naming `wtctl cleanup`.

### Out of scope

- Telling which of the listed environments still have a worktree. The server
  records no path it can rely on.
- Removing anything. That is `wtctl cleanup`.
- A name for a project beyond its ID. The last known path shows where it was.

### Requirements delivered

- **CLI-3**: as a part of `wtctl server`, this is the one command that shows
  other projects.
- **CLI-4**: a person can find what a deleted clone left behind.
- **CLI-1** and **CLI-2** for the new command.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `environments`: gains the list of every project's environments.

## Impact

- **Code:** `src/cli/` gains a subcommand of `wtctl server`. `src/protocol/`
  and `src/server/` let `list_environments` leave out the project.
  `wtctl-registry` lists environments of every project.
- **Dependencies:** none.
- **Public interface:** one command joins the contract.

## Depends on

- `add-cleanup`
