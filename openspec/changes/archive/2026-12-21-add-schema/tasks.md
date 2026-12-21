# Tasks

## 1. The schema

- [x] 1.1 Write `crates/wtctl-config/src/schema.json` for the three kinds of config, with a description and an example of each setting and a whole config of each kind, and offer it as `SCHEMA`. Verify with tests that it is a valid draft-07 schema, that every setting has a description and an example, and that wtctl reads the whole configs.
- [x] 1.2 Turn the cases of the tables in `wtctl-config` into a struct that also says whether the schema refuses the config, and check that in the helpers, with `jsonschema` as a dependency of the tests. Verify that every table passes, and that removing a setting or a rule from the schema makes a test fail.
- [x] 1.3 Add the cases that the tables lack: a number as `base_branch`, `variables` without a value, `length` in quotes, and an unknown setting. Verify that both sides give the answer that the specs name.
- [x] 1.4 Compare the names kept for references and the names of the ranges with those in the schema. Verify that the test fails when one is missing.

## 2. The command

- [x] 2.1 Add `wtctl schema` in `src/cli/schema.rs`, with its help. Verify with an integration test that it works outside a repository without starting a server, and that `data.schema` of `--json` is the same value as the text.
- [x] 2.2 Check in the test of `create` in `wtctl-config` that the schema accepts the config `wtctl init` writes. Verify that the test passes.

## 3. Checks

- [x] 3.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.
- [x] 3.2 Verify that `jsonschema` is not among the dependencies of the binary with `cargo tree -e normal`.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
