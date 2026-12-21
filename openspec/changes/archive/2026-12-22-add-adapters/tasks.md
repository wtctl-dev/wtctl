# Tasks

## 1. The interface

- [x] 1.1 Add the tree of settings, its paths and the name of a resource to `wtctl-model`. Verify with a table of names: short, 48 characters, too long, and two that differ only in where the hyphen is.
- [x] 1.2 Create `wtctl-adapters` with the trait, `Values`, `Plan`, `Failure`, `LeftBehind` and the set of adapters. Verify with a test that a fake adapter is found by its kind, and that a record it cannot read is a failure.

## 2. Setting up

- [x] 2.1 Hash the kind and the settings. Verify with a table of pairs: another order, another quote, another list order, a changed secret, a changed text, and another kind with the same settings.
- [x] 2.2 Sort resources by their links, both ways. Verify with tests for a diamond and for resources without links.
- [x] 2.3 Create what is new and finish what is unfinished, with the checks first, and store in `details` what each path stands for. Verify with tests for a failed check, a failure at each step, the run after it, which does not plan an unfinished resource again, and a secret that gets to the adapter and is not in `details`.
- [x] 2.4 Rebuild what changed, and remove what the config no longer has. Forget each as soon as it is removed. Verify with tests for a changed setting, one that is changed back after the removal, a removal that fails, and something left behind.
- [x] 2.5 Remove a resource again when its record is gone after it was created. Verify with a test that removes the environment in between, also when the adapter fails.

## 3. Taking down

- [x] 3.1 Remove every resource and forget each at once, warn about what stays, and drop the environment. Verify with tests for a failed removal, an unknown kind, a resource that is recorded in between, and an `attach` after half a `detach`.
- [x] 3.2 Use both in the commands: setting up in `wtctl attach`, with an empty list, and taking down in `wtctl detach` and `wtctl cleanup`, with `warnings` in both outputs. Verify with the snapshots of these two, and that the tests of `attach` pass unchanged.
- [x] 3.3 Add the error code `resource_failed`. Verify that it maps to exit status 1.

- [x] 3.4 Store the hash and the secrets of a resource that stays, and drop an environment only with the records that the command knows. Verify with tests for a corrected password, a hash of another form, and a resource that was left behind and is recorded elsewhere.

## 4. Documents

- [x] 4.1 Correct `docs/prd.md` as the proposal lists. Verify that no requirement names `reset` as a command, and that both open questions are out of section 13.

## 5. Checks

- [x] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-resource-records`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
