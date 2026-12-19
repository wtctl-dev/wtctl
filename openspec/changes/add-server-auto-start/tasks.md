# Tasks

## 1. Workspace

- [ ] 1.1 Add the `process` feature to `tokio`, and add to `wtctl-exec` the function that runs a program, waits for it, and returns its exit status and what it wrote on standard error. Verify with a unit test that runs a program that exists and one that does not.
- [ ] 1.2 Add the error codes `auto_start_unavailable` and `auto_start_failed` to `wtctl-model`, each with exit status 1. Verify that the exhaustive matches compile and Clippy passes.

## 2. Platform

- [ ] 2.1 Add to `wtctl-platform` the description of a registration with systemd: the path of the unit file, its content, and the commands to check, register, start and remove. Verify with unit tests that compare the unit file with saved text, for a path with a space and with and without the directory variables.
- [ ] 2.2 Add the same description for launchd: the path of the property list, its content and the commands. Verify with unit tests that compare the property list with saved text, for a path that needs escaping and with and without the directory variables.

## 3. Commands

- [ ] 3.1 Add `wtctl server auto-start` with no argument, and the `auto_start` field of `wtctl server status`, both read from whether the registration file exists. Verify with snapshot tests that both report `false` in private directories.
- [ ] 3.2 Add `wtctl server auto-start on`, following the steps in the design. Verify with an integration test that an empty `PATH` fails with `auto_start_unavailable` and leaves no registration file.
- [ ] 3.3 Add `wtctl server auto-start off`, following the steps in the design. Verify with an integration test that it succeeds and changes nothing when auto-start is off.
- [ ] 3.4 Make `wtctl server start` and `restart` ask the service manager when the registration file exists. Verify that the existing tests of both commands still pass with no registration, and with an integration test that a registration file and an empty `PATH` make `start` fail with `auto_start_unavailable` and leave no server running.

## 4. Whole behaviour

- [ ] 4.1 Check by hand on Linux with systemd: `on`, then log out and in, kill the server, `stop`, `start`, `restart` and `off`, running `wtctl server status` after each. Verify that the server is running after every step except `stop`, that it is back within seconds of the kill, and that the unit file is gone after `off`.
- [ ] 4.2 Run the same check by hand on macOS with launchd, and correct the `launchctl` commands in the design if any step fails. Verify the same outcomes, and that the property list is gone after `off`.
- [ ] 4.3 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change in the pull request that implements it, so the specs
  and the code on `main` do not disagree.
