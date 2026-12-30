# Proposal

## Why

Without `--namespace`, a command works on the root namespace, also in the folder of another app. So `wtctl exec npm run migrate` in
`apps/web` gets the variables of the root namespace. Nothing says so, and the app starts without its variables, or a migration changes the
wrong database. `use-root-namespace` accepted this risk for the sake of one rule, and the guides warn about it. A person or an agent who
has not read them finds out only from the damage.

This change keeps the rule that the folder never chooses the app, and lets wtctl stop where the command is ambiguous. It belongs to
phase 1, because it breaks commands that work today, and there is no release yet.

## What Changes

- **BREAKING:** `env`, `exec`, `shell` and `rotate` fail in the folder of an app other than the root one when they are given no
  `--namespace`. Nothing is run or replaced. The message names the app of the folder and the root namespace, with the flag for each.
- The failure has a new error code, `namespace_required`.
- `--namespace root`, or whatever the root namespace is called, works in every folder, as it does today.
- The guides, the README, the help of the flag and the agent skill say that the flag is needed there.

### Out of scope

- Taking the app from the folder. `use-root-namespace` removed that, because the same command then does different things in different
  folders.
- A project without a root namespace. There, a command without the flag fails already, with `namespace_not_found`.
- `wtctl rotate --all`, which concerns every app.
- An app that the config in force does not have, such as one that only a feature branch has. Its folder is a folder like any other
  until the config is on the base branch, or is chosen with `wtctl attach --config`.

### Requirements delivered

- **NS-4**, in a stricter form: in the folder of another app, the flag is needed.

This change also edits NS-4 in `docs/prd.md`.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `variables`: `env`, `exec` and `shell` in the folder of an app.
- `generators`: `rotate` in the folder of an app.
- `hooks`: a step that calls `wtctl exec` without the flag.

## Impact

- **Code:** `src/cli/`, and `wtctl-model` for the error code. The server and its requests
  stay as they are.
- **Dependencies:** none.
- **Public interface:** breaking for whoever runs one of the four commands in the folder of an app and wants the root namespace,
  also in a step of a hook. A project with a single app at its root notices nothing.

## Depends on

None. `add-monorepo-app-test` gives the flag everywhere, so the two can be done in either order.
