# Tasks

## 1. Workspace

- [x] 1.1 Add the `process` feature to `tokio`, and add to `wtctl-exec` the function that runs a program, waits for it, and returns its exit status and what it wrote on standard error. Verify with a unit test that runs a program that exists and one that does not.
- [x] 1.2 Add the error codes `auto_start_unavailable` and `auto_start_failed` to `wtctl-model`, each with exit status 1. Verify that the exhaustive matches compile and Clippy passes.

## 2. Platform

- [x] 2.1 Add to `wtctl-platform` the description of a registration with systemd: the path of the unit file, its content, and the commands to check, register, start and remove. Verify with unit tests that compare the unit file with saved text, for paths with characters that systemd would interpret, and check that a file of another program or other directories is recognised.
- [x] 2.2 Add the same description for launchd: the path of the property list, its content and the commands. Verify with unit tests that compare the property list with saved text, for a path that needs escaping.

## 3. Commands

- [x] 3.1 Add `wtctl server auto-start` with no argument, and the `auto_start` field of `wtctl server status`, both read from whether the registration file exists. Verify with snapshot tests that both report `false` in private directories.
- [x] 3.2 Add `wtctl server auto-start on`, following the steps in the design. Verify with an integration test that an empty `PATH` fails with `auto_start_unavailable` and leaves no registration file.
- [x] 3.3 Add `wtctl server auto-start off`, following the steps in the design. Verify with an integration test that it succeeds and changes nothing when auto-start is off.
- [x] 3.4 Make `wtctl server start` and `restart` ask the service manager when the registration file exists. Verify that the existing tests of both commands still pass with no registration, and with an integration test that a registration file and an empty `PATH` make `start` fail with `auto_start_unavailable` and leave no server running.

- [x] 3.5 Make `on` and `off` hold a lock, check what they can before they stop anything, and put back the earlier registration and server when they fail. Verify with an integration test in which the service manager refuses.
- [x] 3.6 Make `start` and `restart` fail when the registration names another program or other directories, and make `stop` cancel a start that is still to come. Verify the first with an integration test, and the second by hand.
- [x] 3.7 Make a server that lost its socket fail with the new error code `server_socket_lost`. Verify with the existing integration test.

## 4. Whole behaviour

- [x] 4.1 Check by hand on Linux, in a second systemd user manager with directories of its own: `on`, then end that manager and start it again as a logout and a login do, kill the server, `stop`, `start`, `restart` and `off`, running `wtctl server status` after each. Verify that the server is running after every step except `stop`, that it is back within seconds of the kill, and that the unit file is gone after `off`.
- [x] 4.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change in the pull request that implements it, so the specs
  and the code on `main` do not disagree.
