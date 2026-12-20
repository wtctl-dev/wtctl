# Proposal

## Why

An environment is only an ID so far. The first useful thing it can give an app
is its environment variables, which are the one channel between wtctl and the
app. This change lets the project config declare them, grouped by the app they
belong to.

This change belongs to phase 1.

## What Changes

- The project config gets `namespaces`. A namespace is one app: a name, the
  folder it is in, and its variables. Every variable belongs to a namespace,
  also in a repository that holds a single app.
- `wtctl env` prints the variables of a namespace. It takes the namespace whose
  folder the command is run in, or the one that `--namespace` names.
- `wtctl env` needs an attached worktree, so that an agent that forgot to
  attach finds out before it runs anything.
- `wtctl validate` checks the config and reports every problem it finds, with
  file, line and key. It needs no server and no environment.
- `wtctl init` writes a config with one namespace, `app`, for the root of the
  repository.
- **BREAKING**: a config needs at least one namespace. One that an earlier
  build wrote has to be extended by hand.
- Two error codes: `namespace_not_found` and `not_attached`.

### Out of scope

- A config of its own for each app. `add-config-includes` adds it.
- One config for all worktrees of a project. Until `add-project-wide-config`,
  a command reads the config in its own worktree.
- Running a program with the variables. `add-exec` adds it.
- Values that differ between environments, such as ports, and values that
  refer to others. A value is the text that is in the config, and nothing in
  it is replaced.
- Secrets, env files and resources.
- The JSON Schema (CFG-8), and a config in TOML.

### Requirements delivered

- **NS-1**, **NS-4** and **NS-5**.
- **VAR-1**, in part: the set of variables comes from the config. Ports,
  resources and the vault add to it later.
- **VAR-2**, in part: `wtctl env`.
- **VAR-8**, in part: a value that is not secret is declared once, in the
  config.
- **CFG-7**: `wtctl validate`.
- **CFG-9**, in part: the config that `init` writes has a namespace.
- **CLI-1** and **CLI-2** for the new commands.

This change also edits `docs/prd.md`:

- **NS-2** is removed. It allowed variables outside any namespace, visible in
  all of them. A variable now has exactly one place, and no rule is needed for
  one that is declared twice.
- **NS-4** says that every namespace names its folder. Before, it was optional.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `variables`: The environment variables that wtctl gives to an app: which
  namespace a command works on, which variables it has, and how they are
  handed over.

### Modified Capabilities

- `project-config`: gains namespaces, the rules for them, and
  `wtctl validate`. `wtctl init` writes a namespace.

## Impact

- **Code:** `wtctl-config` reads and checks namespaces, and reports problems as
  a list. `src/cli/` gains two commands.
- **Dependencies:** none.
- **Existing configs:** one without `namespaces` is refused, by `attach` and
  `status --all` too. Nothing is released yet.
- **Public interface:** two commands, one flag, two error codes, the setting
  `namespaces`, and `error.problems` in JSON join the contract.

## Depends on

None.
