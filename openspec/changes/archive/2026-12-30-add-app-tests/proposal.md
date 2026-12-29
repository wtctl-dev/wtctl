# Proposal

## Why

wtctl promises that two agents can work on one app at the same time without clashing. The tests check each part of that on its own,
with small scripts in place of an app. No test runs a real framework, which has habits of its own: it names and deletes databases,
starts more processes, and expects its dependencies to be there.

An experiment with Django showed that this matters. The guide "Tests" says to point a framework at the test database that wtctl
made. Django then stops with a question, or deletes that database after each run.

This change belongs to phase 1, as part of what is left before the first release. It is the first of three. It brings the test with
Django, and the others each add an app to it.

## What Changes

- A test runs one scenario, from `wtctl attach` to `wtctl detach`, with a real app in two worktrees at once: setting up, running the
  app, running its tests, and removing one worktree while the other goes on.
- The first app is a small one in Django. It exists for the test, and is not an example for users to copy.
- The test has a feature of its own, `test-apps`, so that `cargo test` still needs nothing installed. One script starts a Postgres
  server and runs it.
- The guide "Tests" and the README no longer tell every framework to use the database that wtctl made. They say when a framework
  that creates its own is better left alone.
- `docs/prd.md` names the three apps, without Knex, which would test the same as Prisma. One of them gets its Postgres from Compose,
  in place of running every app in both ways.

### Out of scope

- The apps in Phoenix with Ecto and in Express with Prisma. Each is a change of its own that depends on this one:
  `add-phoenix-app-test` and `add-express-app-test`. The second gets its Postgres from Compose.
- The test with two real agents, Claude Code and Codex. The maintainer does it by hand for now, and can use the same apps.
- Running the test in CI, which is still switched off.
- Any change to wtctl itself. If an app shows a fault in wtctl, its fix is a change of its own.

### Requirements delivered

None are new. The test checks these together: ENV-1, ENV-4, VAR-2, VAR-5, PG-2 and HK-2. It is a part of "Phase 1 in detail" in
`docs/prd.md`, and the corrected guide belongs to WEB-4.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `isolation`: what two worktrees of one project can do at the same time.

### Modified Capabilities

- `documentation`: what the guide "Tests" says about frameworks that create their own test database.

## Impact

- **Code:** only tests, in `tests/`, and scripts, in `scripts/`. Nothing in `src/` or `crates/`.
- **Documents:** `README.md`, the guide "Tests", `docs/prd.md` and `docs/constitution/rust.md`.
- **Dependencies:** none for wtctl. The app has Django and psycopg, pinned in a lock file of its own. Running the test needs `uv`.

## Depends on

None.
