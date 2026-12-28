# Tasks

## 1. The hooks

- [ ] 1.1 Add the two hooks to the module `hooks`, with the reverse order of the namespaces, and let `wtctl validate` list their steps. Verify with the table of names and with the snapshot of `validate`.

## 2. Detach

- [ ] 2.1 Run `before-destroy` after the question and before anything is removed, and fail with `hook_failed`. Verify that the resource is still there when the step runs, that a failure removes nothing, and that no step runs after a no.
- [ ] 2.2 Run `after-destroy` when the environment is gone, with only what wtctl says about the worktree, and turn a failure into a warning. Verify the variables of both hooks, and a failure in one of two namespaces.
- [ ] 2.3 Report mistakes before the question, add `--no-hooks`, and list the steps in the JSON. Verify with a step that is not executable, a mistake in a create hook, and a snapshot.
- [ ] 2.4 Ask git for destroy hooks when the config cannot be used. Verify a broken and a missing config, each with and without hooks, and with a hook that is not tracked.
- [ ] 2.5 Look for unfinished work after the last step. Verify in `tests/leasing.rs` with a step that leaves a file, and with one that deletes an ignored folder before the next lease.

## 3. Checks

- [ ] 3.1 Add a test to `tests/compose.rs`: a step of `after-destroy` finds the container gone. Verify with `cargo test --features test-compose --test compose`.
- [ ] 3.2 Verify that `wtctl cleanup` runs no step, with a test in `tests/hooks.rs`.
- [ ] 3.3 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and after `add-create-hooks`.
- Running the tests on macOS is left for later. This change is verified on Linux only.
