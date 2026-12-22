# Tasks

## 1. The server

- [x] 1.1 Mark the resources that use a replaced value, in the same transaction. Verify with tests for a value of the resource, a value of a variable, a link through another resource, and one that is still being created.
- [x] 1.2 Let `RotateValues` cover the values of resources, and keep a value that a resource still uses. Verify with tests for a namespace, for everything, for one variable, and for a value that the config no longer asks for.
- [x] 1.3 Let `MakeValues` keep or replace a value that a resource uses. Verify with tests for a changed generator and a lost key, each with both.

## 2. Renewing

- [x] 2.1 Add `renew` to the interface, and finish an unfinished resource with the operation that was begun. Verify with the fake adapter that a renewal which fails is finished by the next `attach`, and that the data stays.
- [x] 2.2 Renew in `wtctl rotate`, and list the resources in its output. Verify with tests for the order and for a missing value that stops it first, and with a snapshot of the empty list.
- [x] 2.3 Renew in `wtctl attach`, with the action `renewed`. Verify with a test for a changed generator.
- [x] 2.4 Give the old value in `env`, `exec` and `shell`, or warn. Verify with tests for a changed generator and a lost key.

## 3. Documents

- [x] 3.1 Correct GEN-2 and GEN-4 in `docs/prd.md`. Verify that both name resources.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-resource-config`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
