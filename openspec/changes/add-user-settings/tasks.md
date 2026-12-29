# Tasks

## 1. The settings

- [x] 1.1 Add the path of the file to `wtctl-platform`, apart from `Directories`, which are those of a server. Verify with a test for a set, an unset and a relative `XDG_CONFIG_HOME`.
- [x] 1.2 Read and check the file in `wtctl-config`, with the maximum size of the pool. Verify with tests for no file, an empty file, an unknown key and a size of 0, each with its line and key.

## 2. Lease

- [x] 2.1 Count the worktrees of the pool by how they stand, and refuse to create one more than the maximum. Verify with integration tests for a full pool, a full pool with a free worktree, and a maximum that is smaller than the pool.
- [x] 2.2 Hold a lock while counting and creating. Verify with an integration test that starts several leases at once and finds the maximum kept, and with one that a worktree which is given back while `lease` waits is handed out.
- [x] 2.3 Fail in `lease` before anything is changed when the settings cannot be used. Verify with an integration test that names file and line.

## 3. Documents

- [x] 3.1 Describe the file and the setting in the README. Name the file in CFG-10 of `docs/prd.md`, and the settings under `wtctl-config` in `docs/constitution/rust.md`. Say in the agent skill what to do when the pool is full. Verify that the example in the README is accepted.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on Linux only.
