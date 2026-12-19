# Tasks

## 1. Workspace

- [x] 1.1 Create `crates/wtctl-registry` with the workspace lints and a crate comment that says what it owns and that only the server uses it. Add `rusqlite` with its `bundled` feature to `[workspace.dependencies]`. Verify that `cargo build --workspace --locked` succeeds with the updated `Cargo.lock`, which shows that SQLite compiles on the machine.
- [x] 1.2 Add the error code `database_too_new` to `wtctl-model`, with exit status 1. Verify that the exhaustive matches compile and Clippy passes.

## 2. The database

- [x] 2.1 Open or create `wtctl.db`: create the file with mode `0600` before SQLite opens it, and set the journal, `synchronous` and `foreign_keys` as the design says. Verify with a unit test that a new database has mode `0600`, and that opening it a second time succeeds.
- [x] 2.2 Add the layout version and the code that runs the steps, with the one empty first step. Verify with unit tests, on a list of steps made for the test, that missing steps run in order, that a step that fails leaves the version and the content as they were, and that a version higher than the list is refused with the file's bytes unchanged.
- [x] 2.3 Add the one way to make a change: an async function that runs the work in a transaction on a blocking thread, one caller at a time. Verify with unit tests, on a table made for the test, that a change that fails after its first write leaves nothing, and that a change that returned is there after the database is closed and opened again.

## 3. The server

- [x] 3.1 Make the server open the database after it creates its socket and before it answers anyone, and map a failure to `database_too_new` or `server_start_failed`. Verify with integration tests that a started server leaves `wtctl.db` with mode `0600`, that `wtctl server status` with no server creates no file, and that a file that is not a database makes `wtctl server` fail with `server_start_failed`, and that `start` and `stop` wait for a server that is still opening its database.
- [x] 3.2 Add the database's path and layout version to the reply to a `status` request and to the output of `wtctl server status`. Verify with snapshot tests in human form and in JSON, with the path replaced in the snapshot.

## 4. Checks

- [x] 4.1 Add a C compiler to what the "Building" part of `README.md` says wtctl needs, and to the CI workflow if its image lacks one. Verify that a fresh clone builds by following `README.md`.
- [x] 4.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change in the pull request that implements it, so the specs
  and the code on `main` do not disagree.
