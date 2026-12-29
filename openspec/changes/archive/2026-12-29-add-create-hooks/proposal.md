# Proposal

## Why

A new database is empty. After each `wtctl attach` and `wtctl lease`, somebody has to migrate and seed it, and every
agent has to know how. What a new environment needs is different in each project, so wtctl cannot do it. It can call the
scripts of the project at the right moment.

This change belongs to phase 2.

## What Changes

- A project commits scripts in `.wtctl/hooks/before-create` and `.wtctl/hooks/after-create`. `wtctl attach` and
  `wtctl lease` run them before they create the resources, and when everything is ready.
- A file such as `10-migrate.sh` is a step. The steps of a hook run one at a time, in the order of their names. In a
  monorepo, each app has hooks of its own in its folder.
- They run when the environment is new, and when a resource of the app was created or rebuilt. They stay due until every
  step has succeeded.
- A step runs as `wtctl exec` would run it in the folder of the app. `after-create` also learns which resources are new.
- `wtctl exec` and `wtctl shell` give a program four more variables: `WTCTL_ENVIRONMENT`, `WTCTL_WORKTREE`,
  `WTCTL_MAIN_CHECKOUT` and `WTCTL_BRANCH`. So a step can be tried by hand.
- A step that fails makes `attach` fail. The environment stays, and the next `attach` starts again from the first step.
  The message says so, because every step has to be safe to run twice.
- `--no-hooks` skips the hooks for one run of `attach` or `lease`. They stay due, and `wtctl status` says so.
- `wtctl validate` lists the steps, and reports a mistake in their folders. `attach` fails at such a mistake before it
  creates anything.

```
.wtctl/hooks/
  after-create/
    10-restore-dump.sh
    20-migrate.sh
  lib.sh                 a helper, which is no step
```

### Out of scope

- `before-destroy` and `after-destroy`: `add-destroy-hooks`. Until then, a folder of these names with a step in it is a mistake.
- What the agent skill and the README teach about hooks: `add-hook-guidance`.
- Hooks in the config. The folder says everything, and always belongs to the branch that is checked out.
- An order between the hooks of two apps, apart from the root namespace, which comes first.
- Going on from the step that failed. That one can be half done, so it has to be safe to run twice in any case.
- Running a step that was added after the hooks have succeeded. `wtctl exec` runs it by hand.
- A time limit for a step, and a command that runs the hooks again.
- Golden copies of databases. A step can restore one.

### Requirements delivered

- **HK-3**, **HK-4**, **HK-6**, **HK-8** and **HK-10**, and **RES-10** for the part of the hooks.
- **HK-1**, **HK-2**, **HK-5** and **HK-7**, for the create hooks.
- **HK-9**, for the error.

### Open questions settled

None of `docs/prd.md`. These points were open after the discussion, and are proposed here:

- A step that fails at `before-create` keeps the new environment too. Then it can be tried with `wtctl exec`.
- A project that gets its first hook later runs it at the next `attach` in every environment, because none of them has
  had its create hooks yet.
- `attach`, `lease` and `detach` refuse to run inside a step, because `attach` would start the step again without an end.

## Capabilities

### New Capabilities

- `hooks`: the scripts of a project that wtctl runs when an environment is created: where they are, when and how they
  run, and what happens when one fails.

### Modified Capabilities

- `environments`: what a further `attach` does, and what stays when a hook fails.
- `variables`: the variables that `exec` and `shell` add.

## Impact

- **Code:** a module `hooks` in the orchestrator, a way to run a step in `wtctl-exec`, the check for an executable file in
  `wtctl-platform`, the state of the hooks in `wtctl-registry` with a new version of the layout, two requests in the protocol,
  and `attach`, `lease`, `exec`, `status` and `validate`.
- **Public interface:** the folder, the variables, the flag `--no-hooks`, the error codes `hook_failed`, `hook_invalid`
  and `inside_hook`, `hooks` in the JSON of `attach`, `lease` and `validate`, and `hooks_due` in that of `status`.
- **Security:** `attach` runs scripts of the branch without a question. `README.md` names this risk already.
- **Dependencies:** none are new.

## Depends on

- `move-local-state`
