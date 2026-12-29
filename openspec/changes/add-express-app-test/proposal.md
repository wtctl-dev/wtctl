# Proposal

## Why

The apps in Django and Phoenix use a Postgres server that the developer runs. Many projects have theirs in a Compose file, and read
their settings from a `.env`. wtctl tests its Compose resource with containers that only sleep, and nothing tests with a real app that
the services, the databases on them, the hooks and the env file work together.

This change belongs to phase 1, as part of what is left before the first release. It is the last of three, after `add-app-tests`.

## What Changes

- The scenario of `add-app-tests` also runs with a small app in Express with Prisma:
  - Postgres comes from the Compose file of the app, one server for each worktree;
  - the databases for the app and for its tests are on that server;
  - a hook generates the client of Prisma and migrates both databases;
  - `copy` brings `node_modules/`, and wtctl writes the `.env` that Prisma and the app read.
- The scenario also checks that no container, volume or network is left.

### Out of scope

- Prisma 8, which was released on 22 December 2026. See the design.
- Suspending an environment, which the tests of Compose cover.
- Any change to wtctl itself. If the app shows a fault in wtctl, its fix is a change of its own.

### Requirements delivered

None are new. The test checks DKR-1, DKR-2 and VAR-3, besides what `add-app-tests` checks.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `isolation`: an app whose services come from a Compose file.

## Impact

- **Code:** only `tests/`. Nothing in `src/` or `crates/`.
- **Documents:** `docs/constitution/rust.md` for what the test needs.
- **Dependencies:** none for wtctl. The app has Express, Prisma and what they need, pinned in a lock file of its own. Running the test
  needs Node and Docker with Docker Compose.

## Depends on

- `add-app-tests`
