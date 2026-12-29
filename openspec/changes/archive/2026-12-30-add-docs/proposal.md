# Proposal

## Why

The README is the only documentation of wtctl. It is one page of 620 lines, in which a new user has to find the few steps that they
need first. The PRD also asks that the documentation states each known risk plainly, and not all of them are in the README.

This change belongs to phase 1, as part of what is left before the first release. It brings the docs section of the website, with
the pages that everybody needs.

## What Changes

- A docs section under `wtctl.dev/docs`, as designed in Paper, with a list of all pages, the headings of the current page, and a
  link to the next one. `wtctl.dev/docs` leads to "Get started".
- Five pages:
  - **Get started:** from installing wtctl to an app that runs in its own worktree, and cleaning up;
  - **How it works:** what an environment is, what the server does, and which config is in force;
  - **Commands:** every command, with what it is for;
  - **Config file:** every setting of `wtctl.yaml`, with examples, also for a repository with several apps;
  - **Safety:** what wtctl protects, and each known risk.
- The home page and the header lead to the docs.
- `pnpm run check` finds links that lead nowhere, and examples of the config that wtctl does not accept.

### Out of scope

- The guides for databases, Docker Compose, env files, tests, hooks, reusing worktrees and coding agents: `add-guides`. Until then,
  the pages link to the README for them.
- Shortening the README. That is worth doing once the docs are published.
- A search, docs for several versions, and pages that are generated from the code.

### Requirements delivered

- **WEB-3** (phase 1), which this change adds to `docs/prd.md`: the docs lead a new user from installing wtctl to two worktrees that
  run side by side, describe every command and setting, and state each known risk.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `documentation`: what the docs cover, how a reader finds a page, and how the examples stay correct.

### Modified Capabilities

- `website`: the header, the footer and the home page lead to the docs.

## Impact

- **Code:** only `website/`.
- **Documents:** `docs/prd.md` for the requirement, and `AGENTS.md` for the checks of the website.
- **Dependencies:** `@astrojs/mdx`, the official integration of Astro, so that a page can hold the install box.
  `shiki`, which Astro uses already, for its types in the code that colours the examples.

## Depends on

- `add-home-page`
