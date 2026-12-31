# Design

## Context

There is no release and no tag yet. wtctl.dev is not published, so `https://wtctl.dev/install.sh` does not answer. CI and the workflow of the
website run only when they are started by hand.

A static binary for Linux was tried before this was written: with musl, on Alpine, 588 of 589 tests pass as a normal user. The other one
fails because the shell of Alpine cannot be started under another name. The binary also runs on Ubuntu, and takes 5 MB to download.

## Goals / Non-Goals

**Goals:**

- One command installs or upgrades wtctl on Linux and macOS, and a failure leaves what was there.
- A release takes a tag and a look at the draft.

**Non-Goals:**

- More than one channel.

## Decisions

### 1. The files of a release

| File | For |
| --- | --- |
| `wtctl-x86_64-unknown-linux-musl.tar.gz` | Linux, and WSL2, on Intel and AMD |
| `wtctl-aarch64-unknown-linux-musl.tar.gz` | Linux on ARM |
| `wtctl-aarch64-apple-darwin.tar.gz` | Macs with Apple silicon |
| `wtctl-x86_64-apple-darwin.tar.gz` | Macs with an Intel processor |
| `SHA256SUMS` | the checksums of the four |

The names have no version, so that `releases/latest/download/<name>` always leads to the newest one. The script needs no API of GitHub, which
limits how often it can be asked.

Each archive holds `wtctl`, its `LICENSE`, and `THIRD-PARTY-LICENSES`. wtctl has about 100 other packages compiled in. All have a licence
such as MIT or Apache 2.0, and most of those ask for their text to come with the binary. `cargo-about` collects them, and fails for a licence
that its settings do not name.

*Alternative for Linux:* linking to glibc. The binary would run only where glibc is at least as new as on the machine that has built it.

### 2. The workflow

`release.yml` has a job for each binary and one that makes the release:

- **Where:** Linux on `ubuntu-latest` and on GitHub's runner for ARM, each with `musl-tools`. Both for macOS on `macos-latest`, which builds for
  Intel as well.
- **Checks:** the tests of the workspace run on each of these systems before the binary is built. Then the binary has to print its version.
- **Release:** the last job makes a draft with the four archives and `SHA256SUMS`. It fails when the tag is not the version in `Cargo.toml`.

The trigger for tags is there as a comment. Started by hand, the workflow builds everything and keeps it with the run, and makes no release.
Only the last job may write to the repository.

*Alternative:* `cargo-dist`, which writes such a workflow and an install script. Its script knows nothing of the server of wtctl, and the
workflow that it writes is long and is replaced with each of its versions.

### 3. The script

It is `website/public/install.sh`, which the site serves as it is. Until the site is published, it can be run from the repository on GitHub. It
is for `sh`, and needs `curl`, `tar`, and `sha256sum` or `shasum`, which Linux and macOS have or, for `curl`, the command itself needs.

1. It finds the system with `uname`. For anything else than the four, it fails and leads to the docs on building from source. In a shell
   that runs under Rosetta, it takes the binary for Apple silicon.
2. It downloads the archive and `SHA256SUMS` into a temporary folder inside the target folder, so that the last step is a rename.
3. It compares the checksum, unpacks the archive, and has the new binary print its version. So a binary that does not run here replaces
   nothing.
4. It stops the server with the new binary. `wtctl server stop` stops a server of any version, and says whether one was running.
5. It renames the new binary into place, and starts the server if one was running. With auto-start on, the server then runs under the service
   manager again.
6. It says what was installed. When there is something to do, it also says so: the line that puts the folder on the `PATH`, another `wtctl` that
   comes first there, and how to start the server and turn auto-start on. It changes no file of a shell.

All of it is in a function that is called in the last line. A script that is cut off during the download does nothing.

`WTCTL_VERSION` installs a certain version, such as `v0.1.0`, and `WTCTL_INSTALL_DIR` takes another folder. Going back to an older version can
leave a database that it cannot read. `wtctl` says so then.

The checksums come from the same place as the archive. They find a download that is damaged, and do not help against somebody who can change
the release. HTTPS is what protects the way there, and the script allows nothing else.

### 4. A server that cannot be stopped or started

- **It does not stop:** the script fails, and the old binary stays.
- **It does not start again:** the new binary is in place, and the script fails with what wtctl has said. This happens when auto-start was turned
  on by a wtctl in another folder, such as one from `cargo install`. The message of wtctl then names `wtctl server auto-start on`.

### 5. Apple's checks

macOS runs a program that was downloaded with `curl` without asking Gatekeeper, because only browsers and similar apps mark what they download.
On Apple silicon, a binary needs a signature of some kind, and the linker adds one. The maintainer confirms both on a Mac. A binary from the
release page that was downloaded with a browser is blocked at first, and the docs say what to do.

### 6. Tests

`tests/install.rs` runs the script with programs in place of `curl` and `uname`, so it needs no network. The archive that it "downloads" holds the
wtctl that was just built. The tests cover a first install, an upgrade while a server runs, a wrong checksum, a system without a binary, and a
new binary that does not run.

`shellcheck` checks the script in `ci.yml`. The four binaries are only real once the workflow has run, which the maintainer starts by hand.

### 7. Windows

The script is for Unix. A native Windows needs a script of its own and a binary for it. The names of the files leave room for that.

## Risks / Trade-offs

- [Nobody here has a Mac with an Intel processor] → The workflow runs that binary under Rosetta, and nothing more. The release notes say so.
- [Commands that run during an upgrade] → They can fail with `server_not_running` for about a second, or with `version_mismatch`. They can be run
  again.
- [The workflow is switched off, so it can break unseen] → It is started by hand before a release.
