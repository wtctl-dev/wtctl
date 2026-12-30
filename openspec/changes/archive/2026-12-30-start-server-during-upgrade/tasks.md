# Tasks

## 1. The path

- [x] 1.1 Look up the path of the program once, at the start of `start`, `restart` and `auto-start`, and hand it on. Verify that nothing else calls `current_exe`.
- [x] 1.2 Add the test that replaces a copy of wtctl while `restart` waits. Verify that it fails without 1.1, and passes 20 times in a row with it.
- [x] 1.3 Check by hand that `restart` works with auto-start on, with a stand-in for the service manager, and that another version ends in `version_mismatch` with a running server.
- [x] 1.4 Replace `target/debug/wtctl` while `start_waits_for_a_stopping_server_to_exit` runs. Verify that it passes.
- [x] 1.5 Let `auto-start` count a server of another version as running. Check `auto-start on` and `off` by hand, with an upgrade to the same and to another version while they wait.

## 2. Checks

- [x] 2.1 Run the checks in `AGENTS.md`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
