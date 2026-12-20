# Tasks

## 1. Replacing values

- [x] 1.1 Add replacing and removing values to `wtctl-registry`, for all of them, for a namespace and for one. Verify with tests for each, for a value the config no longer asks for, for a port that a program is using, for the last free port, and for no free port.
- [x] 1.2 Add the request `rotate_values` and the error code `not_generated`. Verify that the exhaustive matches compile and Clippy passes.

## 2. The commands

- [x] 2.1 Add `wtctl rotate`, with and without a name and `--namespace`. Verify with integration tests for two worktrees, a namespace, a name with and without one, a namespace that does not exist and one that was taken out, a variable with a text and one that does not exist, with the names in the message, and a worktree that is not attached, and with snapshots of the output.
- [x] 2.2 Name the values that are left behind in `wtctl status`. Verify with snapshots of both forms, and with a config that cannot be used.

## 3. Checks

- [x] 3.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-ports`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
