# Tasks

## 1. Groundwork

- [ ] 1.1 Add the error codes `worktree_copied`, `environment_file_failed`, `database_failed`, `config_not_found` and `config_invalid` to `wtctl-model`, each with exit status 1. Verify that the exhaustive matches compile and Clippy passes.
- [ ] 1.2 Add the number of a file to `wtctl-platform`. Verify with a unit test that it survives a rename and differs for a copy.
- [ ] 1.3 Add `serde-saphyr` to `[workspace.dependencies]`, and reading the config to `wtctl-config` as the design says. Verify with unit tests for a config from `init`, a file that cannot be understood, a missing and a malformed project ID, a `wtctl.toml`, and two configs.

## 2. The server

- [ ] 2.1 Add the table as the second step of the layout, and the four operations to `wtctl-registry`. Verify with unit tests that the same attempt gives the same ID, that removing twice succeeds, and that a list holds only the environments of its project. Update the layout version in the snapshots of `tests/server.rs`.
- [ ] 2.2 Add the four requests, the `environments` field and the error kind `database_failed` to the protocol and the server. Verify that the test that pins the messages every release must understand passes unchanged.

## 3. The commands

- [ ] 3.1 Move the sandbox of `tests/server.rs` to a module that test files share, with `git` on its `PATH` and a function that creates a repository. Verify that the existing tests pass.
- [ ] 3.2 Add the code for the `.wtctl` folder and the function that finds the state of a worktree. Verify with unit tests for each state that needs no server.
- [ ] 3.3 Add `wtctl attach` and `--override`, with their human and JSON forms. Verify with integration tests for the scenarios of attaching, moving, copying both kinds of worktree, a lost database, no server, and a read-only worktree.
- [ ] 3.4 Add `wtctl detach` with its human and JSON forms. Verify with integration tests for an attached worktree, one that is not attached, a copy, a leftover folder, and a branch without a config.
- [ ] 3.5 Add `wtctl status` and `--all` with their human and JSON forms. Verify with snapshot tests for each state, for a deleted worktree, and for two projects on one server.

## 4. Checks

- [ ] 4.1 Correct what `README.md` says the server does: it does not clean up after deleted worktrees on its own, and the CLI does not start it. Verify by reading the rendered section.
- [ ] 4.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
