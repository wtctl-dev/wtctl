# Tasks

## 1. Groundwork

- [ ] 1.1 Add the error codes `not_in_worktree`, `git_failed`, `base_branch_not_found`, `config_exists` and `config_write_failed` to `wtctl-model`, each with exit status 1. Verify that the exhaustive matches compile and Clippy passes.
- [ ] 1.2 Add the ID type to `wtctl-model`, with the rule that makes one out of random bytes. Verify with a unit test that the form is right for the lowest, the highest and some other bytes.
- [ ] 1.3 Add a function to `wtctl-exec` that runs a program in a folder, sets and removes variables, and returns its exit status and both outputs. Verify with a unit test that covers the folder, a variable that is set, one that is removed, and the output.

## 2. The config

- [ ] 2.1 Create `crates/wtctl-config` with the workspace lints and a crate comment that says what it owns. Add `getrandom` to `[workspace.dependencies]`. Verify that `cargo build --workspace --locked` succeeds with the updated `Cargo.lock`.
- [ ] 2.2 Add finding a config at the root of a worktree under its three names, and creating `wtctl.yaml` as the design says. Verify with unit tests that a branch name with a quote and a `#` is written as valid YAML, and that an existing file is never overwritten.

## 3. The command

- [ ] 3.1 Add the module of `src/cli/` that asks git the questions in the design's table, with the mapping to `not_in_worktree` and `git_failed`. Verify through `wtctl init` with integration tests: outside a repository, in a bare repository, with no `git` on the `PATH`, and in a folder below the root.
- [ ] 3.2 Add `wtctl init` and `--base-branch`, with the checks in the design's order and the human and JSON forms. Verify with snapshot tests for a created config, a config that is there already, with and without the flag, and each way the base branch is chosen.
- [ ] 3.3 Add integration tests for the failures that leave nothing behind: a base branch that does not exist, a base branch that already holds a config, and a root that cannot be written to. Verify that each fails with its code and creates no file.

## 4. Checks

- [ ] 4.1 Add git to what `README.md` says wtctl needs. Verify by reading the rendered section.
- [ ] 4.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
