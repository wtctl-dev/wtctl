# Tasks

## 1. The app

- [x] 1.1 Write the Phoenix app in `tests/apps/phoenix`, with its lock file, config, hook and test suite. Verify by hand in a new repository that `wtctl attach` leaves it ready to run, that `wtctl exec --variant test mix test` passes without `MEETING`, and that the hook step succeeds twice.

## 2. The scenario

- [x] 2.1 Let an app say how it is prepared in the main checkout. Verify that the test with Django passes as before.
- [x] 2.2 Add the test with Phoenix. Verify that it passes three times in a row, and leaves no process, database or role behind.
- [x] 2.3 Fail when a dependency is compiled in a worktree. Verify that the test fails when `copy` in the config of the app does not have `_build/`, and undo it.
- [x] 2.4 Check that the scenario finds a clash: point both suites at one database for a moment. Verify that the test fails five times out of five, and undo it.

## 3. Documents

- [x] 3.1 Add the warning and the safer way to the guide "Tests". Verify with `pnpm run check` in `website/`, and by running both ways with the app.
- [x] 3.2 Name Elixir and Erlang in `docs/constitution/rust.md` as what the test needs. Verify the command there by running it.

## 4. Checks

- [x] 4.1 Run the checks in `AGENTS.md` and `scripts/test-apps.sh`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
