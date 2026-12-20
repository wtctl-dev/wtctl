# Tasks

## 1. Replacing the process

- [x] 1.1 Add replacing this process by a program, with variables added to its environment, to `wtctl-exec` and `wtctl-platform`. Verify through the commands in group 2.
- [x] 1.2 Add the error code `exec_failed` to `wtctl-model`. Verify that the exhaustive matches compile and Clippy passes.

## 2. The commands

- [x] 2.1 Move what `wtctl env` does before it prints into a function that all three commands use. Verify that the tests of `env` pass unchanged.
- [x] 2.2 Add `wtctl exec` with `--namespace`. Verify with integration tests for the variables, the folder, the input, arguments that look like flags of wtctl, the exit status, a signal, a program that does not exist, and a worktree that is not attached.
- [x] 2.3 Add `wtctl shell`. Verify with an integration test that gives it a command on its input, with `SHELL` set and without it.

## 3. Checks

- [x] 3.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-namespaces`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
