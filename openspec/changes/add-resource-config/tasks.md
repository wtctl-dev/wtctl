# Tasks

## 1. The config

- [ ] 1.1 Read `resources` in both forms into trees of settings with their lines. Verify with the table of configs: names, no kind, a list, a map, a name that is there twice, and `resources` beside `namespaces`.
- [ ] 1.2 Add the references to outputs. Verify with a table of all forms, and of texts that are close to one.
- [ ] 1.3 Check kinds and settings through the trait `Kinds`. Verify with a fake kind that two problems in two files are reported together, each with its line and key.
- [ ] 1.4 Sort variables and resources in one graph. Verify with tests for a circle through a resource, a misspelt output, and a chain of 10,000.
- [ ] 1.5 Put the schema together from its parts. Verify that it agrees with the code for the fake kind, and that without a kind it accepts only an empty `resources`.

## 2. The values

- [ ] 2.1 Fill in the settings of resources, and tell plain texts from named ones. Verify with a table: a text, the shell, the vault, a generated value, an output, a mix, and each of them through a variable and in a secret setting.
- [ ] 2.2 Resolve outputs in variables. Verify with tests for a ready, an unfinished and a missing resource, one that has other settings in the config, and a lost key.
- [ ] 2.3 Count the references of resources in `wtctl vault list` and `wtctl vault set`. Verify with a test for a value that only a resource refers to.

## 3. The commands

- [ ] 3.1 Set the resources up in `wtctl attach`, and list them in its output. Verify with tests with the fake adapter for a new worktree, a failure before and after the first record, and a missing value, and with a snapshot of the empty list.
- [ ] 3.2 Add the error code `value_missing`. Verify that the message lists every value and its command.
- [ ] 3.3 Show resources in `wtctl status`. Verify with a test for an unfinished one, and with a snapshot of the empty list.

## 4. Documents

- [ ] 4.1 Correct `docs/prd.md`, the constitution and `openspec/config.yaml` as the proposal lists. Verify that each names the exception for `attach`, and that `docs/constitution/rust.md` says who owns which part of the schema.

## 5. Checks

- [ ] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-adapters`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
