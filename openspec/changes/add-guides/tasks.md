# Tasks

## 1. The guides

- [ ] 1.1 Write "Databases". Verify that `pnpm run check` accepts its examples, and that the commands work with a Postgres server.
- [ ] 1.2 Write "Docker Compose", with suspending. Verify that `pnpm run check` accepts its examples, and that the commands work with Docker.
- [ ] 1.3 Write "Env files", with the vault. Verify that `pnpm run check` accepts its examples, and that the warning comes before the setting.
- [ ] 1.4 Write "Tests". Verify that `pnpm run check` accepts its examples.
- [ ] 1.5 Write "Hooks". Verify that each step in it succeeds twice in a row and changes nothing the second time.
- [ ] 1.6 Write "Reuse worktrees", with `copy` and the maximum size of the pool. Verify each command in a new repository.
- [ ] 1.7 Write "Coding agents". Verify the names of the agents against `wtctl skill install --help`.

## 2. The rest of the site

- [ ] 2.1 List the guides and "Safety" on the home page, lead from "Get started" to "Coding agents", and replace the links to the README in the other pages. Verify with screenshots at 390 and 1440 pixels against the design, and with `pnpm run check`.

## 3. Documents and checks

- [ ] 3.1 Add WEB-4 to `docs/prd.md`. Verify by reading it against the proposal.
- [ ] 3.2 Run `pnpm run build`, `pnpm run check` and `openspec validate --all --strict`. Verify that all three pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
