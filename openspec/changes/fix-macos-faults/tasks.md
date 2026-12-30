# Tasks

## 1. The faults

- [ ] 1.1 Ask again when the connection was closed without an answer, or nobody is at its other end. Verify with the two tests in the design, and that the first fails without the fix.
- [ ] 1.2 Let launchd start the server again after one second. Verify with the test of the property list.
- [ ] 1.3 Do not call a caller that is gone another user. Add the unit test.
- [ ] 1.4 Understand both messages of git for a worktree whose repository is gone. Verify with a test for that of 2.56 that fails without the fix.
- [ ] 1.5 Copy a locked file in full, without its lock. Add the test for macOS.

## 2. The tests on macOS

- [ ] 2.1 Change the helper for terminals and the three other places in the design. Verify that all tests pass on Linux, with those of `tests/compose.rs`.

## 3. Checks

- [ ] 3.1 Run the checks in `AGENTS.md` on Linux. Verify that all pass.
- [ ] 3.2 Run the same checks on the Mac. Verify that all pass.
- [ ] 3.3 On the Mac, with the real launchd: run `wtctl server restart` 5 times in a row, and kill the server right after a start. Verify that each restart takes less than 3 seconds, and that the server is back as soon.
- [ ] 3.4 On the Mac, by hand: lease a worktree whose `node_modules` holds a locked file, and detach it. Interrupt 100 commands, and verify that the log names no other user.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
