# Tasks

## 1. The config

- [x] 1.1 Give `VariableName` a variant and show it as `web.test.PORT`, with all variables still default ones. Verify that all tests pass, with `variant` as `null` in the snapshots of `rotate` and `status`.
- [x] 1.2 Read `variants` in a namespace, in an included config and at the top of a root config, with the rules for names, and describe them in the schema with an example. Verify with the table of configs, against the schema too, for both forms, a kept name, `resources` in a variant, and `variants` beside `namespaces` and without `namespace`.
- [x] 1.3 Complete each variant with the variables of its namespace, and refuse a file that a variant names again. Verify with a table of what a variant has: a listed text, a text that is taken over, a generator that is shared, and a variable that only the variant has.
- [x] 1.4 Parse `${namespace.variant.NAME}`, and check references and circles in variants. Verify with the table of configs: a missing variant, a circle that only the variant has, the default value of the same variable, and one problem for one mistake.

## 2. The server

- [x] 2.1 Store the variant with a generated value, with a migration that keeps the values. Verify with a test in which a default value, one of a variant and one of a resource have the same names, plain and encrypted.
- [x] 2.2 Let the scope of one variable fit every variant. Verify with the tables for the scopes of `rotate`, also for a value that is left behind.

## 3. The commands

- [x] 3.1 Add `--variant` to `env`, `exec` and `shell`, and the error `variant_not_found`. Verify through the binary: a value that differs, one that is taken over, two databases or outputs of resources, a missing variant with the hint about the base branch, and `--json` after `exec --variant test`.
- [x] 3.2 Write the env files of variants in `attach` and `rotate`, and report the variant. Verify through the binary that `.env` and `.env.test` hold what `exec` gives without and with the flag.
- [x] 3.3 Let `rotate` and `status` work with variants, and let `status` say when the command for a leftover also replaces another value. Verify through the binary, and check that `rotate --variant` fails with `usage`.

## 4. Documents and checks

- [x] 4.1 Add VAR-11 to `docs/prd.md`, name variants in CFG-1, and show them in `README.md` with a database for tests. Verify that the example in the README passes `wtctl validate`.
- [x] 4.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `scripts/test-postgres.sh` and `openspec validate --all --strict`. Verify that all five pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
