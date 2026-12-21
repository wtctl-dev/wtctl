# Tasks

## 1. The values of a project

- [x] 1.1 Add the table and storing, reading, listing and removing values to `wtctl-registry`. Verify with tests for two projects, a value that is overwritten, one that is removed twice, and a changed key.
- [x] 1.2 Add the requests to `src/protocol/` and `src/server/`. Verify that the exhaustive matches compile, and that the debug form of a request does not hold the value.

## 2. The commands

- [x] 2.1 Add `wtctl vault set <name>` from standard input, and `vault_value_invalid`. Verify with integration tests for a line break at the end, several lines, an empty value, bytes that are not UTF-8, a NUL, a value that is too long, a name with a hyphen, and a worktree that is not attached.
- [x] 2.2 Add `wtctl vault list` and `remove`. Verify with snapshots of both forms for a stored, a missing, an unreadable and an unused value.
- [x] 2.3 Read a value from the terminal in `wtctl-platform`. Verify with a pseudo-terminal that nothing is shown, that a value of 5,000 characters is whole, that several lines and a control character are refused, and that the settings are back after a value, after Ctrl-C and after another signal.
- [x] 2.4 Add `wtctl vault set` without a name, and `no_terminal`. Verify with tests for nothing missing, a value that is skipped, and no terminal.

## 3. The reference

- [x] 3.1 Add `${vault.NAME}` to the references in `wtctl-config`, and describe it in the schema. Verify with the tables of texts and configs.
- [x] 3.2 Put the values in through `src/orchestrator/`, and warn about those that are missing. Verify with unit tests for the two reasons and a chain through two namespaces, and with integration tests of `env`, `env --json` and `exec`, one of them with a variable of the same name in the shell.
- [x] 3.3 Warn in `attach`. Verify with snapshots of both forms, in a new and in an attached worktree.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-secret-values`.
- Running the tests on macOS is left for later, the terminal included. This change
  is verified on Linux only.
