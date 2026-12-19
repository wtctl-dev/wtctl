# Tasks

## 1. Platform and exec

- [x] 1.1 Add to `wtctl-platform` the function that sets a command up so that its process gets a process group of its own, and the function that opens `server.log` with mode `0600` and moves a file larger than 1 MiB to `server.log.old`. Verify with a unit test that a large log is moved aside and a small one is appended to.
- [x] 1.2 Create `crates/wtctl-exec` with the workspace lints and a crate comment that says it is the only place a process is started. Add the function that starts a program apart from the terminal, with the standard streams it is given, and returns its handle, with the one lint exception for `Command`. Verify with a unit test that the started program is in a process group of its own, and that Clippy passes.

## 2. Server

- [x] 2.1 Log with `tracing`, with each line on standard error and starting with the time in UTC. Verify with an integration test that the "listening" line starts with the time, and by hand that a server whose standard error is closed keeps running.
- [x] 2.2 Make the server check every 5 seconds that its socket is still the one it created, and stop without touching the path when it is not. Verify with an integration test that a server whose socket is removed or replaced exits with status 0, and that the file that replaced it is still there.

## 3. Commands

- [x] 3.1 Add `wtctl server start` with its human and JSON forms: ask for status, prepare the log, start `wtctl server` as the child with no flag, and wait for an answer as the design describes. Verify with integration tests for no server, a server already running, a listener that answers with another version, and a server that cannot create its socket, which must fail with `server_start_failed` and name the log file.
- [x] 3.2 Add `wtctl server restart` with its human and JSON forms. Verify with integration tests with and without a running server.
- [x] 3.3 Change the message of `server_not_running` to name `wtctl server start`, and the message of `version_mismatch` to name `wtctl server restart`. Verify that the snapshots that hold these messages are updated and pass.

## 4. Whole behaviour

- [x] 4.1 Add integration tests that the log file holds the "listening" line with mode `0600`, and that `wtctl server stop` ends a detached server. Verify that every test stops the server it started, by checking that no `wtctl` process is left after `cargo test`.
- [x] 4.2 Check by hand, on Linux, that a server started with `wtctl server start` survives closing its terminal, and that `wtctl server --help` shows no flag for detaching. Verify by running `wtctl server status` from a new terminal.
- [x] 4.3 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## 5. Review fixes

- [x] 5.1 Give a detached server none of its caller's open files. Verify with a unit test.
- [x] 5.2 Make `start` wait for a server that is stopping, and then start a new one. Verify with an integration test.
- [x] 5.3 Connect again when a server that exits resets the connection. Verify by hand with many parallel `restart` commands.
- [x] 5.4 Move a large log only while no server holds the lock. Verify with a unit test.
- [x] 5.5 Kill a server that does not answer in time, and give another server a second to answer after the one that was started has exited. Verify the first with a unit test.

## Workflow follow-up

- Archive this change in the pull request that implements it, so the specs
  and the code on `main` do not disagree.
