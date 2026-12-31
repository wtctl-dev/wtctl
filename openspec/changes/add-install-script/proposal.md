# Proposal

## Why

wtctl can only be built from its source today, which takes Rust and a C compiler. The home page tells every visitor to run
`curl -fsSL https://wtctl.dev/install.sh | sh`, and that script does not exist. The first release needs both it and the binaries that it
downloads.

This is in phase 1. It is part of the last step of its order, the first release.

## What Changes

- **An install script** downloads the right binary for Linux or macOS, on Intel or AMD and on ARM, checks it and puts it into
  `~/.local/bin`. It needs no `sudo`.
- **The same script upgrades.** It stops a running server, replaces the binary and starts the server again.
- **A workflow on GitHub** builds the four binaries and puts them into a draft release, which the maintainer checks and publishes. It is
  ready but switched off, like the other two workflows: it runs only when it is started by hand, and then makes no release.
- `docs/maintaining.md` describes how a release is made.

After a restart of the machine, wtctl is still there, but its server runs only if auto-start is on. That exists already. It works with a
binary in `~/.local/bin`, whether or not that folder is on the `PATH`, because the registration holds the whole path. The script says how to
turn it on, and does not do so by itself.

### Out of scope

- Making the release `v0.1.0`, switching on any workflow, and publishing wtctl.dev.
- Homebrew, `cargo install` from crates.io, packages of Linux distributions, and a command such as `wtctl upgrade`.
- Signing with an Apple developer account, and signatures of the binaries.
- A script that uninstalls. The docs say which files to delete.
- Native Windows. In WSL2, the script installs the Linux binary.

### Requirements delivered

Those under "Installing" in section 8 of `docs/prd.md`, which have no IDs: a single binary, prebuilt binaries for Linux and macOS, an
install script, and that it stops a running server before it replaces the binary.

### Open questions settled

`docs/maintaining.md` says that it is not decided how release binaries are built and published. This decides it.

## Capabilities

### New Capabilities

- `installation`: what the install script does on a new machine and on an upgrade, and what a release holds.

### Modified Capabilities

None.

## Impact

- **Code:** none in wtctl itself. New are `website/public/install.sh`, `.github/workflows/release.yml`, `tests/install.rs`, and the folder
  `release/` with the script that packs a binary and the settings of `cargo-about`. `Cargo.toml` gets a setting that leaves the symbols out of
  a release build.
- **Dependencies:** none in wtctl. The workflow uses `cargo-about`, which collects the licences of what is compiled in.
- **Public interface:** the URL of the script, its two variables, and the names of the files in a release.

## Depends on

None.
