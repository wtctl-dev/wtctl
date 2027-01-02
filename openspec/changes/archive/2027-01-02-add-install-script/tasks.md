# Tasks

## 1. The script

- [x] 1.1 Write `website/public/install.sh` for a first install, with both variables. Verify with a test, and with `shellcheck`.
- [x] 1.2 Leave everything as it was when the download, the checksum or the first run of the new binary fails. Verify with a test for each.
- [x] 1.3 Stop the server and start it again on an upgrade. Verify with a test, and by hand with auto-start on.
- [x] 1.4 Say what is left to do. Verify by hand in `sh`, `bash`, `zsh` and `fish`.

## 2. The release

- [x] 2.1 Write `.github/workflows/release.yml`, switched off. Verify with `actionlint`, and by building the binary for Linux in a container the same way.
- [x] 2.2 Put the licences of all that is compiled in into the archives. Verify that a licence that is not named makes it fail.
- [x] 2.3 Add `shellcheck` for the script to `ci.yml`.

## 3. The docs

- [x] 3.1 Describe in `docs/maintaining.md` how a release is made, and how the workflow is switched on.
- [x] 3.2 Add installing, upgrading and uninstalling to the README and to the docs of the website, with what to do after a restart of the machine.

## 4. Checks

- [x] 4.1 Run the checks in `AGENTS.md`, with those of the website. Verify that all pass.
- [x] 4.2 With the maintainer, after the merge, because GitHub starts a workflow by hand only when it is on `main`: start it, and install its binaries on Linux and on the Mac. Verify that macOS does not block it.
- [ ] 4.3 With the maintainer, at the next login on the Mac: verify that a server with auto-start on is there. Until then, only the steps of a logout and a login were run by hand, with `launchctl bootout` and `bootstrap`.

## Workflow follow-up

- Archived before 4.3, as the maintainer decided. It needs no change to the code unless the server is not there.
