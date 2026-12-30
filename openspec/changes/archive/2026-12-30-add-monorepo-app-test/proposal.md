# Proposal

## Why

wtctl promises that every app of a monorepo gets its own port, variables and databases in every worktree, and that the website of a
worktree talks to the API of the same worktree. The tests check this with small scripts and a stand-in for Postgres. The tests with
real apps each have one app, and so do the tests with a real Postgres server and with Docker.

This change belongs to phase 1, as part of what is left before the first release. The apps of the last three changes make it small.

## What Changes

- The scenario of the app tests also runs with a repository that has two apps: the one in Django as `api`, and the one in Express as
  `web`. Both have their databases on one Postgres server, from a Compose file at the root.
- In two worktrees at once, it checks that:
  - each of the four apps has its own port and its own notes;
  - `web` reaches the `api` of its own worktree;
  - all four test suites pass while they overlap.
- The scenario can have more than one app. The other three tests stay as they are, apart from how a suite learns its name.
- The guide "Namespaces" shows how several apps share the services of one Compose file. No page has an example of that yet.

### Out of scope

- Attaching only some namespaces (NS-6), which is not built.
- `wtctl lease` and `wtctl suspend` with real apps. Both have tests of their own.
- More than two apps, and an app at the root of the repository.
- Any change to wtctl itself. If the test shows a fault in wtctl, its fix is a change of its own.

### Requirements delivered

None are new. The test checks NS-1, NS-3, NS-4 and NS-5, besides what the other app tests check. The guide belongs to WEB-4.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `isolation`: several apps in one repository.
- `documentation`: what the guide "Namespaces" shows.

## Impact

- **Code:** only `tests/`, and the cleanup in `scripts/test-apps.sh`. Nothing in `src/` or `crates/`.
- **Documents:** the guide "Namespaces", and `docs/prd.md` and `docs/constitution/rust.md` for the list of apps.
- **Dependencies:** none are new. The test needs what those with Django and Express need.

## Depends on

None. `add-app-tests` and `add-express-app-test` are archived.
