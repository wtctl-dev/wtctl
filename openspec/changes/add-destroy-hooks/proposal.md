# Proposal

## Why

A step of `after-create` can make something that wtctl does not know, such as a storage bucket or an entry in another
system. When the environment goes, nobody removes it. And a container that keeps its data in a folder of the worktree
leaves that folder behind, where the next lease finds it.

This change belongs to phase 2.

## What Changes

- `wtctl detach` runs the steps in `.wtctl/hooks/before-destroy` while everything is still there, and those in
  `.wtctl/hooks/after-destroy` when the environment is gone.
- `before-destroy` runs as `wtctl exec` would run it. `after-destroy` gets only what wtctl says about the worktree, because
  the databases are gone and the ports may belong to another worktree by then.
- A step of `before-destroy` that fails stops `detach`, and nothing is removed. One of `after-destroy` that fails is a warning.
- While `detach` works in a worktree, another `detach` and `attach` fail there, so that a step cannot delete the files of the next session.
- `wtctl detach --no-hooks` removes the environment without running a step.
- In a worktree of the pool, what the steps leave behind counts when `detach` decides whether the worktree is free.
- When the config cannot be used, `detach` works as before, unless the worktree has destroy hooks. Then it fails and names
  `--no-hooks`.

### Out of scope

- Hooks in `wtctl cleanup`. The worktree is gone, and with it the scripts.
- Hooks when `attach` removes or rebuilds a resource. The environment stays, and the create hooks run after a rebuild.
- Removal by the server. It comes in phase 4 (SRV-13).
- Running `after-destroy` again when `detach` was killed after it had removed the environment.

### Requirements delivered

- **HK-1**, **HK-2**, **HK-5** and **HK-7**, for the destroy hooks, and **HK-8** for `detach`.

### Open questions settled

None of `docs/prd.md`. What `detach` does without a config that it can use was open after the discussion, and is proposed
above.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hooks`: two more hooks, which `detach` runs.
- `environments`: `detach` runs them, and their steps can change files.
- `resources`: when `detach` needs the config.

## Impact

- **Code:** `detach` in the CLI, and the module `hooks` of the orchestrator.
- **Public interface:** the two folders, which `wtctl init` creates too, `--no-hooks` on `detach`, and `hooks` in its JSON. The
  error code `detach_running` is new: another `detach` or `attach` gets it while `detach` works in the worktree.
- **Dependencies:** none are new.

## Depends on

- `add-create-hooks`
