# Tasks

## 1. The order

- [ ] 1.1 Copy between the check and the set-up of the resources in `cli::attach`. Verify with integration tests that a failed check copies nothing, and that a resource that fails later leaves the copies.
- [ ] 1.2 Add the warnings about copying to those of a failed `attach`. Verify with an integration test that a file that cannot be copied is named when a resource fails too.

## 2. Checks

- [ ] 2.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on Linux only.
