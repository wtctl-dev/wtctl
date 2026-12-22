# Tasks

## 1. The refresh

- [x] 1.1 Add to `wtctl-skill` a step that brings every installed copy up to date and reports each result. Let `wtctl skill install` use it too. Verify with a table: out of date, current, without the mark, not installed, and one that cannot be written beside one that can.
- [x] 1.2 Run it when the server starts, before it answers, and log what it replaced and what failed. Verify through the binary with `wtctl server start` and with `wtctl server`: an old text is replaced when the command returns, a skill that was removed does not come back, one of the user's own is unchanged, and a read-only folder does not stop the server.

## 2. Documents and checks

- [x] 2.1 Say in `README.md` that a restart of the server refreshes the skill. Verify that AGT-4 in `docs/prd.md` agrees with it.
- [x] 2.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-agent-skill`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
