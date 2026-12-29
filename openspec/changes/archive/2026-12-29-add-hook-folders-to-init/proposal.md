# Proposal

## Why

A project that wants hooks has to know that they are folders in `.wtctl/hooks`, and has to make them by hand under the right
names. Nothing in a new project shows that there are any. `wtctl init` is the moment at which a project starts to use wtctl, so it can make
them.

This change belongs to phase 2.

## What Changes

- `wtctl init` also creates a folder for each hook in `.wtctl/hooks` at the root of the worktree. With `add-create-hooks`, these are
  `before-create` and `after-create`.
- Each folder gets a `README.md`, because git does not commit an empty folder. It says when the hook runs, how a step is named, and that
  each step has to be safe to run twice. wtctl ignores this file when it looks for steps.
- What is there already stays as it is. Only what is missing is created.
- `init` names the folders, and says that they have to be committed together with the config. In JSON, `data` also holds `hook_folders`.

```
wtctl.yaml
.wtctl/hooks/
  before-create/
    README.md
  after-create/
    README.md
```

### Out of scope

- Steps, and examples of them. What a project has to run is its own. `add-hook-guidance` brings the examples.
- The folders of further apps. `init` runs before the config names any, so it knows only the root.
- A project that has a config. `init` still changes nothing there, and its developers create the folders by hand.
- A flag to leave the folders out. They do nothing without a step, and can be deleted.

### Requirements delivered

- **CFG-9**, which this change extends. Its new text is proposed here: "`wtctl init` writes a commented starter config, with a new
  project ID and the base branch. From phase 2, it also creates a folder for each hook, with a file that explains it."
- It helps with **HK-3** and **HK-10**: nobody has to type the name of a hook.

### Open questions settled

None of `docs/prd.md`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: what `init` creates and reports, and what happens when a part of it cannot be created.

## Impact

- **Code:** `init` in the CLI, and the module `hooks` of the orchestrator, which knows the names of the hooks.
- **Public interface:** the folders with their files, and `hook_folders` in the JSON of `init`. No flag or error code is new.
- **Documents:** CFG-9 and "Setting up a project" in `docs/prd.md`.
- **Dependencies:** none are new.

## Depends on

- `add-create-hooks`
