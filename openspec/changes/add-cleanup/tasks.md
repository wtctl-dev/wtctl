# Tasks

## 1. The registry

- [ ] 1.1 Add a migration with `last_known_path` and `last_used` on `environment`, and record both in `wtctl-registry`: the path when it is given, the time when it is more than a minute old. Verify with tests that the time is set when it is old and left alone when it is not, and that the path is kept.
- [ ] 1.2 Make removing an environment answer whether it was there, and listing a project's environments return both fields. Verify with tests for an environment that is there and one that is not.

## 2. The protocol

- [ ] 2.1 Carry the path in `create_environment` and `make_values`, set the last use in the requests the design names, and answer `remove_environment` with whether it removed something. Add the error codes `environment_attached` and `environment_not_found`. Verify that the exhaustive matches compile and Clippy passes.

## 3. The commands

- [ ] 3.1 Send the path from `attach`. Verify with an integration test that a renamed worktree that is attached again shows its new path in `status --all`.
- [ ] 3.2 Show the last known path and the last use of each unmatched environment in `wtctl status --all`. Verify with snapshots of both forms, and with an environment that has neither.
- [ ] 3.3 Add `wtctl cleanup <id>...`. Verify with integration tests for a deleted worktree and its port, two IDs, a folder outside a repository, a linked worktree whose repository was deleted, `environment_attached` for the current and for another worktree with nothing removed, `environment_not_found` with the rest removed and both lists in JSON, no ID, no server, and with snapshots of the output.

## 4. Documents

- [ ] 4.1 Edit `docs/prd.md`: section 6 on the last known path, CLI-4, and the two open questions the proposal names. Verify that nothing else in it still says the server records no path.

## 5. Checks

- [ ] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  before `add-server-environments`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
