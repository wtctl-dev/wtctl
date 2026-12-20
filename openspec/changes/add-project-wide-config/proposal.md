# Proposal

## Why

So far, a command reads the config that its own worktree has checked out. Two
worktrees of a project can then follow two configs, a worktree on an old branch
can have none, and a change to the config reaches a worktree only when its
branch is updated. One config has to be in force for the whole project.

This change belongs to phase 1.

## What Changes

- The config in force is the one that is committed on the base branch,
  whichever branch a worktree has checked out. The included configs come from
  there too.
- As long as the base branch has no config, a worktree uses its own files. So a
  new project works before its config is merged.
- A worktree on a branch from before the config can be attached.
- `wtctl init` creates no second config when the base branch has one.
- `wtctl attach --config <file>` makes one worktree use another file, such as
  the one it has checked out, to try a change. The choice is kept in the
  worktree. `wtctl attach --default-config` ends it.
- `wtctl status` shows a config that was chosen this way.
- `wtctl validate` goes on checking the files in the worktree, because those
  are the ones being edited. It says when they differ from the config in force.
- **BREAKING**: a change to the config has no effect until it is committed on
  the base branch, or chosen with `--config`.

### Out of scope

- Fetching. wtctl reads what git has, and never contacts a remote.
- Bringing an environment in line with a config that has changed (ENV-10).
  Variables are read again by every command, so nothing has to be brought in
  line yet.
- A `--config` flag on any command but `attach`.
- Checking that a chosen file has the same project ID.

### Requirements delivered

- **CFG-5**: one config is in force for the whole project.
- **CFG-2**: a flag points to another file, and the choice is recorded at
  attach.

This change also edits CFG-2 and CFG-5 in `docs/prd.md`, and removes the open
question that it settles.

### Open questions settled

- **How does one project config stay in force while its worktrees are on
  different branches?** wtctl reads it from the base branch, through git, and
  not from the files of the worktree.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: where the config in force comes from, how a worktree uses
  another one, and when `init` creates none.
- `environments`: `attach` gains two flags, and `attach` and `status` show a
  config that was chosen.
- `variables`: the message for a config that is not included says that the
  config in force comes from the base branch. `add-config-includes` adds the
  requirement.

## Impact

- **Code:** `src/cli/` reads files from a branch through git, and
  `.wtctl/environment.json` gains a field. `wtctl-config` takes
  the text of the configs from its caller, and goes on reading files itself.
- **Dependencies:** none.
- **Worktrees that are attached:** they stay attached.
- **Public interface:** two flags of `attach`, a field in the JSON of `attach`
  and `status`, and one in that of `validate` join the contract. No error code
  is added.

## Depends on

- `add-config-includes`
