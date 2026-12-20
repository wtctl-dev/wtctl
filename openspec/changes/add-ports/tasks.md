# Tasks

## 1. Reading generators

- [x] 1.1 Add the generator and the names of the port ranges to `wtctl-model`. Verify that the workspace compiles.
- [x] 1.2 Make `wtctl-config` read the value of a variable as a text or a generator, in both forms of the config. Verify with the table of configs: a generator with and without a range, no kind, an unknown kind, an unknown option, and `1.10` and `1234e567` beside a generator.
- [x] 1.3 Report an unknown range in `validate` only. Verify with a test that `validate` fails and names the ranges, and that reading the same config succeeds.

## 2. Making values

- [x] 2.1 Add the question whether a port is in use to `wtctl-platform`. Verify with a test that has a listener on `127.0.0.1`, on `::1` and on every address.
- [x] 2.2 Add the table as step 2 of the layout, and let a change fail for a reason of its own. Verify that the tests of the layout and of changes pass.
- [x] 2.3 Add making and listing values to `wtctl-registry`, with the choice of a port. Verify with tests for a repeated request, a range that was changed, a full range, a full common range that undoes the change, and the values of a removed environment.

## 3. The commands

- [x] 3.1 Add the requests `make_values` and `list_values` and the error code `no_free_port`. Verify that the exhaustive matches compile and Clippy passes.
- [x] 3.2 Work out the variables of a namespace in `src/orchestrator/`, and use it in `env`, `exec` and `shell`. Verify with integration tests for two worktrees, two namespaces, a port that is added later, one that is taken out and put back, one whose range is changed, and the server started again.
- [x] 3.3 Make missing values in `attach`. Verify with integration tests that a second `attach` adds a new port, and that one with a broken config changes nothing.
- [x] 3.4 Show the ports in `wtctl status`. Verify with snapshots of both forms, and in a worktree without a config.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
