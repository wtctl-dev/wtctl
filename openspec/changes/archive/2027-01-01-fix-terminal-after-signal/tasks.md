# Tasks

## 1. The terminal

- [x] 1.1 Set the terminal back a second time after a signal. Verify with a test that forces the order from the design, and that fails without it.
- [x] 1.2 Let `SIGINT` give way to `SIGTERM` and `SIGHUP`. Verify by hand that `kill` ends the list by `SIGTERM`, and Ctrl-C by `SIGINT`.
- [x] 1.3 Make sure that a choice in the list no longer counts after a signal. Verify by hand with the return key right after the signal.
- [x] 1.4 Repeat the runs from the design, ten times as many. Verify that the terminal is right and the signal is the one that was sent in all of them.

## 2. Checks

- [x] 2.1 Run the checks in `AGENTS.md`. Verify that all pass.
- [x] 2.2 With the maintainer, after the merge: start the workflow `Release`. Verify that the tests pass on both Macs.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
