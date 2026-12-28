# Proposal

## Why

Hooks are to be committed in `.wtctl/hooks`. Today, git ignores all of `.wtctl`, and `wtctl detach` deletes it,
because it holds only what wtctl keeps for itself. The two have to be apart before a project can put anything there.

This change belongs to phase 2. It prepares `add-create-hooks`.

## What Changes

- wtctl keeps its own files in `.wtctl/local`: the ID of the environment, the mark of the pool, unfinished copies, and
  the worktrees of the pool.
- Git ignores `.wtctl/local`, and nothing else in `.wtctl`. This still needs no change to a file of the project.
- `wtctl detach` removes `.wtctl/local`. It removes `.wtctl` only when nothing else is in it.
- **BREAKING**: a worktree that was attached before does not count as attached any more, and a worktree of the pool no
  longer belongs to it.

```
.wtctl/
  hooks/                 of the project, committed (from add-create-hooks on)
  local/                 of wtctl, ignored
    .gitignore
    environment.json
    worktrees/
```

### Out of scope

- Hooks themselves: `add-create-hooks` and `add-destroy-hooks`.
- Moving what is there already. There has been no release, so nobody but the maintainer has such a folder. Before the
  new version is installed, run `wtctl detach` in each attached worktree, remove the worktrees of the pool with
  `git worktree remove`, and delete the `.wtctl` folder that is left in the main checkout.
- Other files of the project in `.wtctl`, such as the config.

### Requirements delivered

- **ENV-15**, and **ENV-14** as `docs/prd.md` has it now.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `environments`: where the ID of the environment is kept, what git ignores, and what `detach` removes.
- `leasing`: where `lease` creates worktrees without the setting.

## Impact

- **Code:** `folder` and `pool` in the CLI, and the folder for unfinished copies in the orchestrator.
- **Public interface:** the path of the worktrees that `lease` creates. No command, flag or error code changes.
- **Dependencies:** none are new.
- **Documents:** `README.md` names the new folder of the pool.

## Depends on

None
