# Tasks

## 1. Listing

- [x] 1.1 Let `wtctl-registry` list the environments of every project, and let `list_environments` leave out the project. Verify with a test for two projects.
- [x] 1.2 Add `wtctl server environments`. Verify with integration tests for two projects in a folder outside a repository, a deleted clone, no environments and no server, and with snapshots of both forms.

## 2. Checks

- [x] 2.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-cleanup`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
