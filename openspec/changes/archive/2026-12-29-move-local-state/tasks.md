# Tasks

## 1. The folder

- [x] 1.1 Add `LOCAL_FOLDER` to `wtctl-model`, and let `cli/folder.rs` create, read and remove `.wtctl/local`. Verify with its unit tests, and with new ones for a link at `.wtctl/local` and for a file of the project that is there after `remove`.
- [x] 1.2 Let an `attach` that fails before the worktree names its environment remove only the folders that it made, and one that fails later remove what `detach` does. Verify with a test in which the check of a resource fails and `.wtctl/hooks` holds a file.
- [x] 1.3 Move the unfinished copies of the orchestrator to `.wtctl/local/copies`. Verify with the tests of copying and of env files.

## 2. The pool

- [x] 2.1 Move the mark, the lock and the worktrees of the pool. Verify with `tests/leasing.rs`, and with a test that `wtctl detach --yes` in the main checkout leaves both a leased worktree and a committed file in `.wtctl`.

## 3. Documents

- [x] 3.1 Name `.wtctl/local/worktrees` in `README.md`. Verify that no document names another path in `.wtctl` for a file of wtctl.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.
- [x] 4.2 Run `scripts/test-postgres.sh` and `cargo test --features test-compose --test compose`. Verify that both pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Before the new version is installed, detach the worktrees of this machine and remove those of its pools, as the proposal says.
- Running the tests on macOS is left for later. This change is verified on Linux only.
