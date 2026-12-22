# Proposal

## Why

Many tools read their settings from a file such as `.env` or `.env.local`, and a developer often starts
an app without `wtctl exec`. Such an app has the wrong port and the wrong database today. A `.env` that is
copied from the main checkout even points it at the database of the main checkout. This change lets a
project name the files, and `wtctl attach` writes the variables of the environment into them.

This change belongs to phase 1.

## What Changes

- A namespace can declare `env_files`, a list of files. Their paths start at the folder of the namespace.
- `wtctl attach` writes every variable of the namespace into each of them, with its final value. The files
  are equivalent to what `wtctl exec` gives a program.
- wtctl replaces the whole file, whatever is in it, also when git tracks it. A file that no namespace names
  is never touched.
- `wtctl rotate` writes the files again, because it replaces values that are in them. `env`, `exec` and
  `shell` do not write them, and `wtctl vault set` says to run `wtctl attach`.
- A variable without a value is left out of the file, with a warning. `attach` also warns when git does not
  ignore a file, because the file can hold secrets.
- `wtctl validate` and `wtctl schema` know `env_files`.

### Out of scope

- Other values for the same variables, such as another database for tests: `add-variants`, the next change.
  Until then, a namespace has one set of variables, and all of its files are the same.
- A template for the file. The config has every name and every value already.
- Keeping what the file held before, or lines that a developer adds to it.
- Removing files. They stay after `wtctl detach`, and also when the config no longer names them.

### Requirements delivered

- **VAR-3** and **VAR-4**.
- **CFG-1**, **CFG-7** and **CFG-8**, for env files.

This change also corrects `docs/prd.md`. VAR-4 asks for a marked block in the file and refuses a file that
git tracks. It will say that wtctl writes the whole file. Section 9 gets two risks: the first `attach`
replaces a file that the developer wrote, and the file holds secrets in plain text, also after `detach`.

The product principles and `openspec/config.yaml` say that wtctl only modifies what it created, with one
exception for `attach`. An env file that the config names becomes a second one.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `env-files`: which files wtctl writes the variables into, when, in what form, and what it reports.

### Modified Capabilities

- `project-config`: the setting `env_files`.
- `environments`: `attach` in an attached worktree also writes env files. It can fail at one, and can warn
  about one.
- `copying`: that the worktree keeps what it has is a rule for copying, and not for all of `attach`.
- `variables`: a value of the shell is stored in an env file.

## Impact

- **Code:** `wtctl-config` reads the setting. `cli::env` gives the variables of any namespace to whoever asks.
  A new module `orchestrator::env_files` writes the files, `cli::env_files` reports on them, and `cli::git`
  tells which of them git does not ignore.
- **Public interface:** `env_files` in the config and in the output of `attach` and `rotate`, and `warnings`
  in the output of `rotate`.
- **Dependencies:** none are new.

## Depends on

None
