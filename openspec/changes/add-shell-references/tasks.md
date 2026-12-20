# Tasks

## 1. The reference

- [ ] 1.1 Add `${shell.NAME}` to the references in `wtctl-config`. Verify with the tables of texts and configs, with a variable that adds to its own.
- [ ] 1.2 Add the advice to the message about `${HOME}`. Verify with an integration test of `validate`.

## 2. Values that are missing

- [ ] 2.1 Work out references to the shell in `src/orchestrator/`, and leave out variables without a value together with those that refer to them. Verify with tests for an empty value, a value that is not UTF-8, a part of a path, and a chain through two namespaces.
- [ ] 2.2 Let `wtctl-exec` take variables away when it replaces the process, and use it in `exec` and `shell`. Verify with an integration test in which the caller has a variable of the same name.

## 3. Warnings

- [ ] 3.1 Add warnings to the output code of the CLI. Verify with an integration test of `env` that looks at standard output, standard error and the status.
- [ ] 3.2 Warn in `env`, `exec` and `shell`, and add `warnings` to the JSON of `env`. Verify with a snapshot, and with a test that nothing is said about a namespace that is not used.

## 4. Checks

- [ ] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-references`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
