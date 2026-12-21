# Tasks

## 1. The values of an environment

- [x] 1.1 Add the table to `wtctl-registry`, and remove its rows with the environment. Verify with tests for two environments, and for the database after one is removed.
- [x] 1.2 Pick the value that applies when values are read and listed, and give the requests a scope. Verify with tests for a value of the environment, of the project, of neither, and one of the environment that cannot be decrypted.

## 2. The flag

- [x] 2.1 Add `--environment` to `wtctl vault set` and `remove`. Verify with integration tests for two worktrees, going back to the project's value, a worktree that is not attached, a copy, and the flag without a name.
- [x] 2.2 Add the source to `wtctl vault list`. Verify with snapshots of both forms, in an attached worktree and in one that is not.

## 3. The variables

- [x] 3.1 Use the environment's value in `env`, `exec`, `shell` and in the warnings of `attach`. Verify with integration tests for a value that only the environment has, one that cannot be decrypted while the project has one, and a worktree that was detached and attached again.

## 4. What the review found

- [x] 4.1 Keep a value of an environment for one project. Verify with tests for a worktree that goes over to the config of another project and back.
- [x] 4.2 Fail to read values for an environment that the server does not know. Verify with a test in `wtctl-registry`.
- [x] 4.3 Encrypt every secret value together with where it is kept. Verify with a test for a value that was copied to another row.
- [x] 4.4 Raise the limit for an answer of the server. Verify with an integration test for values that take up more than 1 MiB.
- [x] 4.5 Report a value as removed when the request was sent again. Verify with an integration test for a server that exits before it answers.

## 5. Checks

- [x] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-vault-values`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
