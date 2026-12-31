# Tasks

## 1. The script

- [ ] 1.1 Write `website/public/install.sh` for a first install, with both variables. Verify with a test, and with `shellcheck`.
- [ ] 1.2 Leave everything as it was when the download, the checksum or the first run of the new binary fails. Verify with a test for each.
- [ ] 1.3 Stop the server and start it again on an upgrade. Verify with a test, and by hand with auto-start on.
- [ ] 1.4 Say what is left to do. Verify by hand in `sh`, `bash`, `zsh` and `fish`.

## 2. The release

- [ ] 2.1 Write `.github/workflows/release.yml`, switched off. Verify with `actionlint`, and by building the binary for Linux in a container the same way.
- [ ] 2.2 Put the licences of all that is compiled in into the archives. Verify that a licence that is not named makes it fail.
- [ ] 2.3 Add `shellcheck` for the script to `ci.yml`.

## 3. The docs

- [ ] 3.1 Describe in `docs/maintaining.md` how a release is made, and how the workflow is switched on.
- [ ] 3.2 Add installing, upgrading and uninstalling to the README and to the docs of the website, with what to do after a restart of the machine.

## 4. Checks

- [ ] 4.1 Run the checks in `AGENTS.md`, with those of the website. Verify that all pass.
- [ ] 4.2 With the maintainer: start the workflow by hand, and install its binaries on Linux and on the Mac. Verify that macOS does not block it, and that a server with auto-start on is there after a new login.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
