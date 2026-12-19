# Tasks

## 1. Workspace

- [x] 1.1 Create `crates/wtctl-platform` with the workspace lints and a crate comment that says what it owns. Add `rustix` and `tempfile` to `[workspace.dependencies]`, and the `net`, `io-util`, `signal` and `time` features to `tokio`, each with only what this change uses. Verify that `cargo build --workspace --locked` succeeds with the updated `Cargo.lock`.
- [x] 1.2 Add the error codes `server_not_running`, `server_already_running`, `server_start_failed`, `server_unreachable` and `version_mismatch` to `wtctl-model`, each with exit status 1. Verify that the exhaustive matches compile and Clippy passes.

## 2. Platform

- [x] 2.1 Add the directory rule to `wtctl-platform`: the state and runtime directories from the XDG variables and `HOME`, with a variable that is not an absolute path counted as unset. Verify with unit tests for each variable set, unset and relative.
- [x] 2.2 Add the server's lock and the local endpoint to `wtctl-platform`: create the directories with mode `0700`, take the lock, remove a socket left behind, bind, set mode `0600`, accept only the owner, and connect. Verify with a unit test that a second lock attempt fails while the first is held.

## 3. Protocol

- [x] 3.1 Add the request and reply messages and their one-line JSON framing to `src/protocol/`, with the size and time limits, and the `status` and `stop` requests. Verify with a unit test that pins the exact text of a `stop` request and of a `version_mismatch` refusal, since both must stay the same in every release.

## 4. Server

- [x] 4.1 Add the server's log module, and add the sentence about the server's log to `docs/constitution/rust.md`. Verify that Clippy passes with no lint exception for printing.
- [x] 4.2 Add `server::run`: take the lock, listen, handle each connection in the order the design gives, and stop on a `stop` request, the interrupt signal or the terminate signal. Verify with integration tests that a second server fails with `server_already_running`, also when it is given another `XDG_RUNTIME_DIR`, that a hand-written request with another version is refused, and that a hand-written `stop` with another version stops the server.
- [x] 4.3 Make `cli::run` async and return either an exit status or "run the server", and make `main` run the server and hand its result to the output code. Verify that `wtctl server` runs until stopped, and that `wtctl server --json` prints `{"schema_version":1,"data":{}}` when it exits.

## 5. Commands

- [x] 5.1 Add the code in `src/cli/` that sends one request and reads one reply, and maps each outcome to an error as the design's table says. Verify with integration tests that use a listener inside the test: a `version_mismatch` refusal makes `status` report a running server of that version, and a connection closed without an answer fails with `server_unreachable`.
- [x] 5.2 Add `wtctl server status` and `wtctl server stop` with their human and JSON forms. Verify with snapshot tests for both commands with and without a server, including that `stop` returns only once the socket is gone.

## 6. Whole behaviour

- [x] 6.1 Add integration tests for what spans the groups above: the modes of the directory and the socket, a server killed outright whose socket is then reported as "not running" and replaced by a new server, and the terminate signal ending the server with status 0. Verify that they pass on Linux.
- [x] 6.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change in the pull request that implements it, so the specs
  and the code on `main` do not disagree.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
