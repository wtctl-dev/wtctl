# Tasks

## 1. The config

- [x] 1.1 Read `env_files` in a namespace, in an included config and at the top of a root config, into a list of paths with a type of their own. Verify with the table of configs: each rule for a path, a single text, `env_files` beside `namespaces` and without `namespace`.
- [x] 1.2 Refuse a file that is named twice, in one namespace or in two. Verify with the table of configs, with `./.env` and with a namespace above.
- [x] 1.3 Describe `env_files` in the schema, with an example, and say that wtctl replaces the whole file. Verify that the tests that compare the schema with the code pass.

## 2. The files

- [x] 2.1 Let `cli::env` give the variables of any namespace for an environment and a config that are known already. Verify that the tests of `env` and `exec` pass unchanged.
- [x] 2.2 Turn variables into the text of a file in `orchestrator::env_files`. Verify with a table of values: each form, those that are left out, and an empty one.
- [x] 2.3 Write a file through `.wtctl`, private and only when it differs. Verify with tests for a link, a link on the way, the folder of an app that is missing, permissions, and a second run that keeps the modification time.

## 3. The commands

- [x] 3.1 Write the files at the end of `attach`, and report `env_files` and the warnings. Verify through the binary: the same values as `exec` for two namespaces and two worktrees, a `.env` that `copy` brings from the main checkout, a missing value of the vault and of the shell, a folder in the place of the file, and a snapshot of the JSON.
- [x] 3.2 Warn about files that git tracks or does not ignore. Verify through the binary with one of each.
- [x] 3.3 Write the files at the end of `rotate`, and report `env_files` and `warnings`. Verify through the binary that the file of one namespace gets the new port of another, and that a failure names `wtctl attach`.
- [x] 3.4 Let `wtctl vault set` name `wtctl attach` when the config has env files. Verify through the binary.

## 4. Documents and checks

- [x] 4.1 Correct `docs/prd.md`: VAR-3, VAR-4, CFG-1 and section 9. Add the exception to `docs/constitution/product-principles.md` and `openspec/config.yaml`, and show `env_files` in `README.md`. Verify that each says what was built.
- [x] 4.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## 5. After the review

- [x] 5.1 Refuse `.git` and `.wtctl` in any case, also in the folder of a namespace, and files that differ only in case. Verify with the table of configs, against the schema too.
- [x] 5.2 Write nothing into the empty folder of a submodule. Verify through the binary, for `attach` and `rotate`.
- [x] 5.3 Ask git what it ignores also when `GIT_LITERAL_PATHSPECS` is set. Verify through the binary.
- [x] 5.4 Name the resources that `attach` has removed when an env file cannot be written. Verify with the tests for Postgres.
- [x] 5.5 Use `.wtctl` only when a file differs, and name it when it cannot be used. Verify with a test for a worktree in which it cannot.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
