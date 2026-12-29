# Tasks

## 1. The folders

- [x] 1.1 Add to the module `hooks` of the orchestrator a way to create the folder of each hook with its `README.md`. Verify with unit tests that files which are there stay as they are, that a file or a link in the way is an error which names it and that nothing is written through the link, and that the search for hooks finds no step and no mistake in what was created.

## 2. Init

- [x] 2.1 Let `wtctl init` create the folders before the config, once every check has passed. Verify in `tests/init.rs` the files that a new project gets, that a clone has them, that a project with a config gets none, and that a base branch which does not exist leaves nothing behind.
- [x] 2.2 Fail with `config_write_failed` when a folder cannot be created, and leave no config. Verify with a file in the way, with a run after it is gone, and with the tests of a read-only folder and a full disk that are there.
- [x] 2.3 Name the folders in the human form, and add `hook_folders` to the JSON. Verify with the snapshots of both forms, with and without a config.

## 3. Documents and checks

- [x] 3.1 Change CFG-9 in `docs/prd.md` to the text of the proposal, and say in "Setting up a project" that `init` creates the folders. Verify that both agree with what was built.
- [x] 3.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and after `add-create-hooks`.
- Running the tests on macOS is left for later. This change is verified on Linux only.
