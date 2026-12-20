# Tasks

## 1. The generator

- [x] 1.1 Add the kind `text` with its length to `wtctl-model` and `wtctl-config`. Verify with the table of configs: no length, the lengths 0, 1, 1024 and 1025, a word, and an option of another kind.
- [x] 1.2 Make the text in `wtctl-registry`. Verify with a test of its length and its characters.
- [x] 1.3 Cover a changed kind and a changed length. Verify with a test that the value is replaced for both, that the port is free afterwards, and that writing the default length changes nothing.
- [x] 1.4 Verify with an integration test that two worktrees get different texts and keep them.

## 2. Checks

- [x] 2.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-ports`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
