# Proposal

## Why

Django creates its test database by itself, and its dependencies are installed by a hook. Many projects work the other way: their tests
use the database that they are given, and an install without a cache takes long, because everything is compiled. Nothing tests with a
real app that a database from wtctl and copied dependencies serve such a project.

This change belongs to phase 1, as part of what is left before the first release. It is the second of three, after `add-app-tests`.

## What Changes

- The scenario of `add-app-tests` also runs with a small app in Phoenix with Ecto:
  - its tests use a second database from wtctl, through the variant `test`;
  - `copy` brings `deps/` and `_build/` from the main checkout, and the test fails if a dependency is compiled again.
- The guide "Tests" warns that tests which run without `--variant` use the database of the app, and may empty it.

### Out of scope

- Phoenix with assets, LiveView or Oban. They add nothing that concerns wtctl.
- Any change to wtctl itself. If the app shows a fault in wtctl, its fix is a change of its own.

### Requirements delivered

None are new. The test checks CAC-1 and VAR-11, besides what `add-app-tests` checks. The guide belongs to WEB-4.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `isolation`: a new worktree that starts with the dependencies of the main checkout, and tests with a database from wtctl.
- `documentation`: the warning in the guide "Tests".

## Impact

- **Code:** only `tests/`. Nothing in `src/` or `crates/`.
- **Documents:** the guide "Tests", and `docs/constitution/rust.md` for what the test needs.
- **Dependencies:** none for wtctl. The app has Phoenix, Ecto and what they need, pinned in a lock file of its own. Running the test
  needs Elixir and Erlang.

## Depends on

- `add-app-tests`
