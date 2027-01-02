# Tasks

## 1. Finding out

- [x] 1.1 Add `version_check` to the user's settings, with its description in the docs. Verify with a test that a wrong value is named like those of other keys.
- [x] 1.2 Ask for the newest release with `curl`, and take only a version of three numbers from the answer. Verify with tests for each kind of answer.
- [x] 1.3 Run this in the server of a release: when it starts, once a day, and an hour after a failure. Verify with tests when it is due, and by hand that a server without network starts and stops as fast as before.
- [x] 1.4 Have the registration for auto-start carry `XDG_CONFIG_HOME`. Verify with tests for systemd and launchd that one without it still fits.

## 2. Telling

- [x] 2.1 Add the notice and `newer_version` to `wtctl status` and `wtctl server status`. Verify with tests through the binary, also that `wtctl exec` stays as it is.
- [x] 2.2 Add the lines to the skill. Verify by reading it as an agent would, and that its commands exist.

## 3. Installing

- [x] 3.1 Have the script find out the version first, and do nothing when it is there. Verify with tests that nothing is downloaded and the server goes on.
- [x] 3.2 Add the lock. Verify with a test for two runs at once and for a lock that was left behind, and by hand with auto-start on in a container with systemd.

## 4. Docs and checks

- [x] 4.1 Update the PRD, the README, and the pages on upgrading and on the settings, with what GitHub sees. Verify with the checks of the website.
- [x] 4.2 Build with `release/package.sh`, and try everything from the start of the server to the notice, with a program in place of `curl`.
- [x] 4.3 Run the checks in `AGENTS.md`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Build the release files again before `v0.1.0`, because those of 31 December 2026 do not have this.
