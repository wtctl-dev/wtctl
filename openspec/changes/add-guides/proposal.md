# Proposal

## Why

After "Get started", a user has a question of their own: how do my tests get a second database, how do I seed it, how do I keep
`node_modules`? The answers are in the README, between everything else.

This change belongs to phase 1, as part of what is left before the first release. It completes the docs with one guide for each of
these tasks.

## What Changes

- Seven guides, each short and with examples to copy:
  - **Databases:** a Postgres database for each worktree, and how to name the server;
  - **Docker Compose:** a copy of the services for each worktree, and suspending those that nobody needs right now;
  - **Env files:** a `.env` for tools that read one, and secrets in the vault;
  - **Tests:** other values and a second database;
  - **Hooks:** migrating and seeding a new worktree, with steps that are safe to run twice;
  - **Reuse worktrees:** `wtctl lease`, copying caches, and the maximum size of the pool;
  - **Coding agents:** installing the skill, and what an agent then does.
- The home page lists the guides and "Safety" under "Get started", as designed.
- The pages of `add-docs` link to the guides in place of the README.

### Out of scope

- The snippet for the setup hooks of harnesses (AGT-5), which is planned as work of its own.
- Guides for single frameworks, such as Phoenix or Django. They fit with the example apps of phase 1.
- Shortening the README.

### Requirements delivered

- **WEB-4** (phase 1), which this change adds to `docs/prd.md`: the docs have a guide for each kind of resource, and for env files,
  tests, hooks, leasing and coding agents.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `documentation`: the guides, and what each has to say.
- `website`: the home page lists the guides.

## Impact

- **Code:** only pages in `website/`.
- **Documents:** `docs/prd.md` for the requirement.
- **Dependencies:** none are new.

## Depends on

- `add-docs`
