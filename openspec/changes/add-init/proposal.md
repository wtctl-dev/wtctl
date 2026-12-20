# Proposal

## Why

Everything wtctl records belongs to a project, so wtctl needs a way to tell
which project a worktree is part of. A path cannot do that, because folders
are moved and copied. The committed project config can: it is the one file
that every worktree of a project has.

This change belongs to phase 1.

## What Changes

- `wtctl init` creates `wtctl.yaml` at the root of the worktree it is run in.
  The file holds two things: a project ID that wtctl makes up, and the base
  branch, which is the branch new work starts from.
- `--base-branch <name>` sets the base branch. Without it, the base branch is
  the default branch of `origin`, and `main` when git knows none.
- `init` fails when the base branch does not exist, instead of writing a name
  that something would stumble over later.
- `init` never changes a config that is already there, and never creates a
  second one while the base branch already holds one. Two configs would mean
  two project IDs for one project.
- Five error codes: `not_in_worktree`, `git_failed`, `base_branch_not_found`,
  `config_exists` and `config_write_failed`.

### Out of scope

- Reading the config. Nothing reads the project ID before
  `add-environments`, and nothing reads the base branch before the changes
  that copy files from the base worktree or create worktrees.
- Namespaces, resources, variables, hooks and every other setting, with
  `wtctl validate` and the JSON Schema. Each comes with the change that first
  needs it.
- How one config stays in force for a project while its worktrees are on
  different branches. The project ID is the same in every copy of the file,
  so nothing depends on the answer yet. `add-project-config` settles it.
- Writing a config in TOML. `init` writes YAML only.
- Writing the agent skill.

### Requirements delivered

- **CFG-9**, in part: `wtctl init` writes a commented config. It holds what
  exists so far, and later changes add to it.
- **CFG-1**, in part: the config is one file at the root, for which YAML is
  the form `init` writes.
- **CLI-1** and **CLI-2** for the new command.

### Open questions settled

None. This change settles no open question from `docs/prd.md`. It changes
what the document says a project is: the project is identified by the ID in
its config, and no longer by its main checkout.

## Capabilities

### New Capabilities

- `project-config`: The committed file that describes a project to wtctl:
  where it is, how it is created, and what each setting in it means.

### Modified Capabilities

- `cli`: gains what holds for every command that works on a worktree: which
  worktree that is, and how it fails outside one or when git fails.

## Impact

- **Code:** `src/cli/` gains the command, and the code that asks git about
  the worktree. `wtctl-exec` gains a way to run a program in a folder and
  read what it prints.
- **New crate:** `crates/wtctl-config`, which `docs/constitution/rust.md`
  already lists.
- **Dependencies:** `getrandom`, to make up IDs. The design justifies it.
- **Programs:** wtctl needs `git` from now on, for the commands that work on
  a worktree. The server does not use it.
- **The user's repository:** `init` writes one file, which the user commits.
- **Public interface:** one command, five error codes, and the names and
  meaning of the two settings join the contract.

## Depends on

None.
