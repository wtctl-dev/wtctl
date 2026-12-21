# Tasks

## 1. The values of an environment

- [ ] 1.1 Add the table to `wtctl-registry`, and remove its rows with the environment. Verify with tests for two environments, and for the database after one is removed.
- [ ] 1.2 Pick the value that applies when values are read and listed, and give the requests a scope. Verify with tests for a value of the environment, of the project, of neither, and one of the environment that cannot be decrypted.

## 2. The flag

- [ ] 2.1 Add `--environment` to `wtctl vault set` and `remove`. Verify with integration tests for two worktrees, going back to the project's value, a worktree that is not attached, a copy, and the flag without a name.
- [ ] 2.2 Add the source to `wtctl vault list`. Verify with snapshots of both forms, in an attached worktree and in one that is not.

## 3. The variables

- [ ] 3.1 Use the environment's value in `env`, `exec`, `shell` and in the warnings of `attach`. Verify with integration tests for a value that only the environment has, one that cannot be decrypted while the project has one, and a worktree that was detached and attached again.

## 4. Checks

- [ ] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-vault-values`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
