# Tasks

## 1. What the tests share

- [x] 1.1 Move the helpers that find and remove what a project has on the Docker engine from `tests/compose.rs` to a shared module. Verify that `cargo test --features test-compose --test compose` passes with the same tests as before.
- [x] 1.2 Let an app of the scenario say where its services are, on the Postgres server of the shell or on the Docker engine. Verify that the test with Django passes as before.

## 2. The app

- [x] 2.1 Write the Express app in `tests/apps/express`, with its lock file, Compose file, config, hook and test suite. Verify by hand in a new repository that `wtctl attach` leaves it ready to run, that `wtctl exec --variant test npm test` passes without `MEETING`, and that the hook step succeeds twice.

## 3. The scenario

- [x] 3.1 Add the test with Express. Verify that it passes three times in a row, and leaves no process, container, volume or network behind, also after a run that is made to fail.
- [x] 3.2 Check that the scenario finds a clash: point both suites at one database for a moment. Verify that the test fails five times out of five, and undo it.

## 4. Documents

- [x] 4.1 Name Node and Docker Compose in `docs/constitution/rust.md` as what the test needs, and how to run the apps that do without Docker. Verify each command there by running it.

## 5. Checks

- [x] 5.1 Run the checks in `AGENTS.md`, `cargo test --features test-compose --test compose` and `scripts/test-apps.sh`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
