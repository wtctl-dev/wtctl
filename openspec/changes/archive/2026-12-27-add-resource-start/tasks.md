# Tasks

## 1. The interface

- [x] 1.1 Give the operations of `Adapter` and `Adapters` that need it the folder of the namespace, and pass it from `attach` and `rotate`. Verify with orchestrator tests that a resource uses the file in a worktree that was moved, and is removed without one, and that `rotate` replaces nothing when the namespace of a resource is gone.
- [x] 1.2 Add `start` to `Adapter` and `Adapters`, which does nothing unless an adapter says otherwise. Verify that `postgres` needs no change for it.

## 2. Attach

- [x] 2.1 Start each ready resource that is kept, in its order. Verify with orchestrator tests for one that has stopped, one that cannot be started, one that uses it, one whose environment is removed meanwhile, and a running one that another `attach` makes anew.

## 3. Documents

- [x] 3.1 Correct RES-2 in `docs/prd.md`, and the interface and the open point in `docs/design/resources.md`. Verify that both name the new operation.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.
- [x] 4.2 Run `scripts/test-postgres.sh`. Verify that databases behave as before.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on Linux only.
