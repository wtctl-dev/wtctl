# Proposal

## Why

In a repository with several apps, one config for all of them means that every
app's changes meet in the same file. Whoever prefers it should be able to keep
each app's settings in that app's folder, where they change together with its
code.

This change belongs to phase 1.

## What Changes

- The config can be split. The root config lists the folders of the apps under
  `include`, and each of these folders has a config of its own, which describes
  one namespace: `namespace` for its name, and `variables`.
- A project uses one of two forms, and the developer chooses:

  | | `namespaces` | `namespace` and `variables` |
  | --- | --- | --- |
  | Root config without `include` | required | not allowed |
  | Root config with `include` | not allowed | for an app at the root |
  | Included config | not allowed | required, `variables` is optional |

- Both forms give the same namespaces, and no command behaves differently.
- A command that is run in a folder with a config that is not included says so,
  instead of using the namespace of a folder above it.
- `wtctl validate` checks all the files.

### Out of scope

- Including folders by a pattern, such as `apps/*`, and finding the configs
  without a list. A pattern can be added later without breaking a config.
- An included config that includes others.
- Converting one form into the other. `wtctl init` writes the first form.
- One config for all worktrees of a project, which `add-project-wide-config`
  adds.

### Requirements delivered

- **CFG-3**: each app in a monorepo can keep its own config.
- **CFG-1**, in part: both forms have one schema for the same things.

This change also edits CFG-1 and CFG-3 in `docs/prd.md`, to say that there are
two forms and that they are not mixed.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: gains the second form. `add-namespaces` adds the first one.
- `variables`: a folder with a config that is not included belongs to no
  namespace. `add-namespaces` introduces the capability.

## Impact

- **Code:** `wtctl-config` reads several files and combines them. The commands
  change only where they choose a namespace.
- **Dependencies:** none.
- **Existing configs:** nothing changes for a config without `include`.
- **Public interface:** the settings `include` and `namespace`, and the second
  place for `variables`, join the contract. No error code is added.

## Depends on

- `add-namespaces`
