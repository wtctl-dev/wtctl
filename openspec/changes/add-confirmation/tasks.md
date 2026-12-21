# Tasks

## 1. Asking

- [ ] 1.1 Add the module that lists, asks and reads the answer, the flag `--yes` with `-y`, and the error code `not_confirmed`. Verify with a table of answers, and with a test that nothing of the question is on standard output.
- [ ] 1.2 Fail with `no_terminal` when nobody can be asked. Verify with a snapshot of the message, which names `--yes` and what would be removed.

## 2. The commands

- [ ] 2.1 Ask in `wtctl detach`, after its checks. Verify with integration tests for the flag, no terminal, a terminal, a worktree that is not attached, and a copy.
- [ ] 2.2 Ask once in `wtctl cleanup`. Verify with integration tests for two IDs, one that the server does not know, and one that is attached.
- [ ] 2.3 Correct the help of both commands. Verify that `wtctl cleanup --help` no longer says that it asks for no confirmation.

## 3. Documents

- [ ] 3.1 Correct ENV-8, ENV-11, AGT-2 and section 4 in `docs/prd.md`. Verify that each place in which an agent detaches names `--yes`.

## 4. Checks

- [ ] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-resource-records`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
