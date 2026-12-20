# Tasks

## 1. The config

- [x] 1.1 Read `namespaces` in `wtctl-config` with the line of every key, and check the rules for names, folders, variables and values. Return every problem with its file, line and key, and the settings wtctl does not know apart from them. Verify with a unit test that goes through a table of configs, one for each rule, and one config with two problems.
- [x] 1.2 Add finding the namespace of a folder to `wtctl-config`. Verify with a unit test for a folder inside, one whose name starts the same, nested namespaces, and no match.
- [x] 1.3 Write the namespace `app` in the config that `wtctl init` creates, with a comment and an example of a variable that is commented out. Verify that the snapshot of `tests/init.rs` shows it and that the created config can be read.

## 2. The commands

- [x] 2.1 Add the error codes `namespace_not_found` and `not_attached` to `wtctl-model`, and `problems` to the error of an invalid config in both output forms. Verify with a snapshot test of `wtctl attach` with a broken config, with and without `--json`.
- [x] 2.2 Add `wtctl validate`. Verify with snapshot tests for a valid config, two problems, an unknown setting, a folder that does not exist, and two configs.
- [x] 2.3 Add asking git for the current folder below the root, and `wtctl env` with `--namespace`. Verify with integration tests for the scenarios of `variables`, among them a shell that evaluates the output.

## 3. Checks

- [x] 3.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
