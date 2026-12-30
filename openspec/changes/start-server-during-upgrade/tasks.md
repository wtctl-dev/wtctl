# Tasks

## 1. The path

- [ ] 1.1 Look up the path of the program once, at the start of `start`, `restart` and `auto-start`, and hand it on. Verify that nothing else calls `current_exe`.
- [ ] 1.2 Add the test that replaces a copy of wtctl while `restart` waits. Verify that it fails without 1.1, and passes 20 times in a row with it.
- [ ] 1.3 Check by hand that `restart` works with auto-start on, with a stand-in for the service manager, and that another version ends in `version_mismatch` with a running server.
- [ ] 1.4 Replace `target/debug/wtctl` while `start_waits_for_a_stopping_server_to_exit` runs. Verify that it passes.

## 2. Checks

- [ ] 2.1 Run the checks in `AGENTS.md`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
