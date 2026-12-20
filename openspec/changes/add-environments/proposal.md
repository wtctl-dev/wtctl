# Proposal

## Why

Databases, ports and variables will all belong to the environment of a
worktree, and nothing can be added to an environment before there is one.
This change adds the environment itself: how a worktree gets one, how wtctl
recognises it later, and how it is given back.

This change belongs to phase 1.

## What Changes

- `wtctl attach` gives the current worktree an environment with an ID that
  the server issues. Any worktree can attach, in any order, whichever tool
  created it. Attached again, a worktree keeps the environment it has.
- The ID is kept in `.wtctl/environment.json` at the root of the worktree. The
  folder is ignored by git without a change to the project's own
  `.gitignore`. A worktree without it is not attached.
- wtctl tells a copied worktree from one that was renamed or moved. In a copy,
  `attach` stops, and `wtctl attach --override` gives it an environment of its
  own. The environment of the original is never touched.
- `wtctl detach` removes the environment and the `.wtctl` folder, and nothing
  else. In a copy, it stops.
- `wtctl status` reports on the current worktree. `wtctl status --all` reports
  on every worktree of the project, and on environments for which it finds no
  worktree.
- The server records which environments a project has. It records no path.
- wtctl reads the project ID from the project config.
- Five error codes: `worktree_copied`, `environment_file_failed`,
  `database_failed`, `config_not_found` and `config_invalid`.

### Out of scope

- Anything inside an environment: resources, ports, variables, hooks, caches
  and copied files. An environment is only an ID so far.
- `wtctl cleanup`, which will remove environments whose worktree is gone.
  Until then they stay listed in `wtctl status --all`.
- Creating and removing worktrees.
- The base worktree. It attaches and detaches like any other. Whether
  detaching it needs a flag (ENV-8) is settled in the change that gives it a
  meaning.
- Two commands that change the same worktree at the same moment. The worst
  they can leave now is an unused ID. The open question in `docs/prd.md`
  stays open for the first change that creates a resource.
- A config in TOML. Such a file is found, and refused with a message that
  says so.
- Any command that shows more than one project. That belongs under `wtctl
  server`, in a later change.

### Requirements delivered

- **ENV-1** and **ENV-3**: an existing worktree gets an environment, and has
  at most one.
- **ENV-9**: the server issues a stable ID, which is kept in the worktree and
  does not depend on the branch or the path.
- **ENV-4** and **ENV-11**, for an environment without resources.
- **SRV-4**: the registry covers every project of the user. With
  `add-registry`, this completes it.
- **SRV-7**, for the new requests: each is one change or one read, and safe to
  repeat.
- **CLI-3**, in part: `status` shows worktrees and their environments. Ports
  come with the change that allocates them.
- **CFG-4**: more than one config in a folder is an error.
- **CLI-1** and **CLI-2** for the new commands.

### Open questions settled

- **Where in the worktree is the environment ID kept, and what happens when a
  worktree is moved or copied?** In `.wtctl/environment.json`. A worktree that
  is moved keeps its environment. A copy has none until `attach --override` is
  run in it.

## Capabilities

### New Capabilities

- `environments`: The environment of a worktree: how it is created,
  recognised, reported on and removed. What an environment holds belongs to
  the capability of each kind of resource.

### Modified Capabilities

- `project-config`: gains how the config is found and read. `add-init`
  introduces the capability.
- `server`: the scenario for the layout version in `status` names the number
  1, and this change raises the number.

## Impact

- **Code:** `src/cli/` gains three commands and the code for the `.wtctl`
  folder. `src/protocol/` and `src/server/` gain four requests.
  `wtctl-registry` gains its first table, and with it layout version 2.
  `wtctl-config` learns to read. `wtctl-platform` gains the number that
  identifies a file.
- **Dependencies:** `serde-saphyr`, to read YAML. The design justifies it.
- **The user's worktree:** one folder, `.wtctl`, which git ignores.
- **Upgrading:** a server of this version updates the database, and an older
  wtctl then refuses it, as the `registry` spec says.
- **Public interface:** three commands, two flags, five error codes and the
  JSON of the commands join the contract.

## Depends on

- `add-init`
