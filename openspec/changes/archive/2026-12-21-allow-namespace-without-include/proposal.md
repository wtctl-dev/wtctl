# Proposal

## Why

Many repositories hold one app. Its config has to list that app under
`namespaces`, with a name and a folder, although there is nothing to tell it apart
from. The shorter `namespace` with `variables` exists, but only beside `include`,
which such a project has no use for.

This change belongs to phase 1.

## What Changes

- A root config can describe its own app with `namespace` and `variables`, without
  `include`:

  ```yaml
  project: w8n3r6ty
  base_branch: main
  namespace: root
  variables:
    LOG_LEVEL: debug
  ```

- The two forms are told apart by `namespaces`. With it, the root config declares
  every app. Without it, each config describes the app in its own folder, and
  `include` adds those in other folders.
- `namespaces` does not go together with `namespace`, `variables` or `include` at
  the top level.
- `wtctl init` writes `namespace: root` in place of `namespaces`.
- The schema that `wtctl schema` prints follows, and shows this form first.

Every config that is valid today stays valid and means the same.

### Out of scope

- `variables` without `namespace`. It stays an error, so that the name of a
  namespace is always written somewhere.
- Rewriting existing configs. Nothing has to be changed in them.

### Requirements delivered

- **CFG-3**, whose wording changes with it: the second form no longer needs
  `include`.
- **CFG-9**, in part: the starter config of `wtctl init`.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: the two forms of a root config, what `init` writes, and which
  settings do not go together.

## Impact

- **Code:** the rules of the root config and the schema in `wtctl-config`, and the
  text that `init` writes. The server and its database are not concerned.
- **Documents:** CFG-3 in `docs/prd.md`.
- **Public interface:** more configs are valid, and none fewer.

## Depends on

- `add-schema`
