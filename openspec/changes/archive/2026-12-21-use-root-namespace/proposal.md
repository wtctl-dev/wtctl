# Proposal

## Why

`env`, `exec` and `shell` take the namespace from the current folder. So the same
command does different things in different folders, and whoever runs it has to
know where one namespace ends and the next begins. `rotate` does not do so, which
makes the commands differ from each other as well.

This change gives all of them one rule: without `--namespace`, a command works on
the root namespace, whichever folder it is run in.

This change belongs to phase 1.

## What Changes

- The root namespace is the one whose `path` is `.`. A project has one at most.
- `env`, `exec`, `shell` and `rotate` work on the root namespace, and on another
  one only with `--namespace <name>`. The current folder no longer matters.
- When the project has no root namespace, they fail with `namespace_not_found`
  and list the namespaces.
- `wtctl rotate` rotates the values of the root namespace, and
  `wtctl rotate PORT` one value of it. `wtctl rotate --all` rotates every value
  in every namespace.
- `wtctl init` calls the root namespace `root`, and no longer `app`. Any other
  name still works for it. No other folder can have a namespace called `root`.
- The check for a config in the current folder that the project does not include
  is gone, because the folder is no longer asked. The advice for an app that only
  a branch has is now given when `--namespace` names it, or when it is the one at
  the root and there is no flag.

### Out of scope

- Taking `path` out of the config. Once the folder selects nothing, it says
  which namespace is the root one, and where an included config is.
- A context that holds the variables of every namespace. Two apps can each have a
  `PORT`, and a program can get only one. The root namespace can refer to the
  variables of the others.

### Requirements delivered

- **NS-4**, in a new form: the root namespace is the default, and a flag selects
  another.
- **GEN-4**: `--all` for a whole environment.

This change also edits NS-4 and GEN-4 in `docs/prd.md`.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `variables`: the root namespace takes the place of the namespace of the folder.
- `generators`: `rotate` works on the root namespace, and gains `--all`.
- `project-config`: `init` writes `root`, and the name is kept for the root.

## Impact

- **Code:** `src/cli/` and `wtctl-config`. The server and its requests stay as
  they are.
- **Dependencies:** none.
- **Public interface:** breaking for anybody who runs `env`, `exec` or `shell` in
  the folder of an app without `--namespace`, and for a config that calls another
  folder `root`. There is no release yet. The JSON keeps its form.

## Depends on

- `add-rotate`
