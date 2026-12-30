# Tasks

## 1. The scenario

- [ ] 1.1 Tell each suite its name and how many meet, in all three apps. Verify that the three tests pass, that each suite passes alone without the variables, and that a shared database still makes each test fail.
- [ ] 1.2 Separate the repository from its apps in `tests/apps.rs`, and let the steps go through all apps. Verify that the three tests pass three times in a row.

## 2. The monorepo

- [ ] 2.1 Add `tests/apps/monorepo` with the configs, the Compose file and the migrate step, and put the repository together from the apps in Django and Express. Verify with `wtctl validate` in the result, and that each hook step succeeds twice.
- [ ] 2.2 Add the test. Verify that it passes three times in a row, and leaves no process, container, volume, network or folder behind, also after a failure and after Ctrl-C.
- [ ] 2.3 Check that `web` reaches the `api` of its own worktree. Verify that the test fails when `API_URL` has a fixed port, and undo it.
- [ ] 2.4 Check that the scenario finds a mix-up between apps and between worktrees: point `api` at the database of `web`, and then two suites at one database. Verify that the test fails each time, and undo it.

## 3. Documents

- [ ] 3.1 Add the shared Compose file to the guide "Namespaces". Verify with `pnpm run check` in `website/`, and by attaching a worktree with the configs of the guide.
- [ ] 3.2 Name the monorepo under "Phase 1 in detail" in `docs/prd.md`. Verify by reading it against the proposal.

## 4. Checks

- [ ] 4.1 Run the checks in `AGENTS.md` and `scripts/test-apps.sh`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
