# Proposal

## Why

`detach` removes an environment, but it finds the environment through the
`.wtctl` folder of the worktree. When that folder is gone, nothing can remove
the environment, and it keeps its ports, and later its databases. This happens
in ordinary work:

- a worktree is deleted without `detach`, by `git worktree remove`, by `rm -rf`,
  or by a harness at the end of a session;
- a whole clone is deleted, with its main checkout;
- the `.wtctl` folder is deleted, for example by `git clean -fdx`, and `attach`
  makes a new environment;
- a worktree is moved to another filesystem, counts as a copy, and
  `attach --override` makes a new environment.

`wtctl status --all` already shows such an environment as having no worktree.
Only its ID is shown, which tells a person nothing about where it came from.

This change belongs to phase 1.

## What Changes

- `wtctl cleanup <id>...` removes the environments it is given, as `detach`
  would, and asks for no confirmation. It works in any folder, also outside a
  repository, so that the environments of a deleted clone can be removed too.
- Inside a repository, it refuses an environment that a worktree there still
  has, removes nothing, and names `wtctl detach`.
- An ID that the server does not know is reported, the others are removed, and
  the command fails with `environment_not_found`.
- `attach` records the path of the worktree each time it is run. The server
  keeps it as the last known path, only to show it to people. It never uses it
  to find a worktree or to decide anything.
- The server records when each environment was last used by a command in its
  worktree.
- `wtctl status --all` shows the last known path and the last use of each
  environment that no worktree has.
- Two error codes: `environment_attached` and `environment_not_found`.

### Out of scope

- Hooks. `cleanup` runs none, also once hooks exist: it is a way out when the
  normal path was not taken, and the worktree a hook would run in is gone.
  Anything that must be removed for certain belongs in an adapter.
- Listing the environments of every project, for a clone that was deleted.
  That is `add-server-environments`.
- Removing anything automatically. Releasing idle environments is phase 4
  (IDL-1 to IDL-8).
- Marking the main checkout's environment (ENV-8). Phase 4 needs it first.
- Agents. `cleanup` is not one of the agent commands (CLI-5).

### Requirements delivered

- **CLI-4**: `wtctl cleanup` removes what deleted worktrees left behind, and
  only what a person names.
- **SRV-11**: a person removes the environment of a deleted worktree with
  `wtctl cleanup`.
- **CLI-1** and **CLI-2** for the new command.

This change also edits `docs/prd.md`:

- Section 6 says that the server records the last known path of a worktree,
  only to show it, instead of no path at all.
- CLI-4 says that `cleanup` works by ID from any folder, and runs no hooks.
- The open question on idle worktrees no longer says that the server records
  no path.

### Open questions settled

- **Where does a destroy hook run when its worktree no longer exists?** For
  `cleanup`: nowhere, because it runs no hooks. The question stays open for the
  unattended removal of phase 4 (SRV-13), and moves to that phase.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `environments`: gains the command, the last known path and the last use, and
  `status --all` shows both.

## Impact

- **Code:** `src/cli/` gains a command. `src/protocol/` and `src/server/`
  carry the path and answer whether an environment was removed.
  `wtctl-registry` gains a migration with two columns.
- **Dependencies:** none.
- **Public interface:** one command and two error codes join the contract.
  `unmatched` in the JSON of `status --all` becomes a list of objects. No
  release has been made, so the schema version stays 1.

## Depends on

None.
