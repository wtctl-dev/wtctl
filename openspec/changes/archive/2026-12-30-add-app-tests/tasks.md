# Tasks

## 1. What the tests share

- [x] 1.1 Move the helpers that find and remove a project's databases and roles from `tests/postgres.rs` to a shared module. Verify that `scripts/test-postgres.sh` passes with the same tests as before.
- [x] 1.2 Split the start of the server out of `scripts/test-postgres.sh` into `scripts/with-postgres.sh`. Verify that `scripts/test-postgres.sh` works as before, also with the name of one test, and leaves no container behind.

## 2. The app

- [x] 2.1 Write the Django app in `tests/apps/django`, with its lock file, config, hooks and test suite. Verify by hand in a new repository that `wtctl attach` leaves it ready to run, that its suite passes without `MEETING`, and that each hook step succeeds twice.

## 3. The scenario

- [x] 3.1 Add the feature `test-apps` and `tests/apps.rs`, with the app in two worktrees that are attached at once and run at once. Verify that a note added in one is not in the other.
- [x] 3.2 Run both suites at once while the apps run. Verify that both pass, that the notes of the apps are unchanged, and that only the databases of wtctl are left.
- [x] 3.3 Detach one worktree, then the other. Verify that the second app goes on, that nothing is left on the server, and that no process of the test is left, also after a run that is made to fail.
- [x] 3.4 Check that the scenario finds a clash: point both suites at one database for a moment. Verify that the test fails five times out of five, and undo it.
- [x] 3.5 Add `scripts/test-apps.sh`. Verify that it passes three times in a row, and that plain `cargo test --workspace` does not build the test.

## 4. Documents

- [x] 4.1 Correct the guide "Tests" and the README on frameworks that create their own test database. Verify with `pnpm run check` in `website/`, and against what Django does in 3.2.
- [x] 4.2 Update how the tests are run in `docs/constitution/rust.md` and the README, and the example apps under "Phase 1 in detail" in `docs/prd.md`. Verify each command by running it.

## 5. Checks

- [x] 5.1 Run the checks in `AGENTS.md`, `scripts/test-postgres.sh` and `scripts/test-apps.sh`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
