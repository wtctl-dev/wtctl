# Tasks

## 1. Reading and checking references

- [x] 1.1 Split the text of a variable into text and references in `wtctl-config`. Verify with a table of texts: each form, several in one text, `$${`, a `$` alone, a `${` without an end, and a default as in a shell.
- [x] 1.2 Refuse the ten names that are kept, in both forms of the config. Verify with the table of configs.
- [x] 1.3 Check references when all files are read, and keep the order in which the variables can be worked out. Verify with tests for a misspelt namespace and variable, a circle of one, a circle through two files, two ways to one variable, and a file that cannot be read.

## 2. Putting in the values

- [x] 2.1 Work out the variables in `src/orchestrator/` in that order. Verify with tests for a reference to a reference, the ID of the environment, a value that looks like a reference, and a chain of 10,000 variables.
- [x] 2.2 Add the error code `variable_too_long`, and stop at the limit. Verify with a test of values that double.
- [x] 2.3 Verify with integration tests that `wtctl exec` in one namespace gets the port of another, that `validate` shows a circle with file, line and key, and that `exec` with a circle starts nothing.

## 3. Checks

- [x] 3.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-ports`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
