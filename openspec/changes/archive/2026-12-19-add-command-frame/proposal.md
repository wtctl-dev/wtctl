# Proposal

## Why

wtctl has no commands yet: the binary prints a placeholder. The coding agent
is the most frequent caller of the CLI, and it depends on output it can parse
and on error codes it can act on. Every command must print in two forms and
report failures the same way, so the part that does this has to exist before
the first real command is written.

This change belongs to phase 1.

## What Changes

- Replace the placeholder with a command line that has subcommands, `--help`
  and `--version`.
- Add a global `--json` flag. With it, a command prints exactly one JSON
  document on standard output, on success and on failure.
- Add a global `--formatted` flag, used with `--json`, that indents the JSON
  for a person to read.
- Fix the shape of the JSON: a wrapper that carries a schema version, and
  either `data` or `error`.
- Fix how a failure is reported: an error code and a message, printed as text
  on standard error or as the `error` of the JSON document, and an exit
  status of 0, 1 or 2.
- Define the first error code, `usage`, for a command line wtctl cannot
  accept.
- Add the first command, `wtctl version`, which reports the version of the
  binary in both forms.

### Out of scope

- The server, the project config, and every command other than `version`.
- Any error code other than `usage`. Each later change adds the codes its
  own failures need.
- Warnings in the JSON output. The wrapper leaves room for them, and the
  change that first needs one adds them.
- What `version` reports beyond the version number, such as the commit or
  the build target. That waits for the design of release builds.
- Coloured output.
- A published reference of the error codes for users. Until the website has
  documentation, the specs are where the codes are documented.
- How `wtctl exec` reports its own failures alongside the exit status of the
  command it runs.

### Requirements delivered

- **CLI-1** and **CLI-2**, for what every command shares: the two output
  forms, the schema version, the error codes and the exit statuses. A later
  command meets both by being built on this.

`wtctl version` is not itself a requirement in `docs/prd.md`. It is here
because the shared behaviour needs one command to be checked through, and
because AGT-3 later needs an agent to read the version of the binary.

### Open questions settled

None. This change settles no open question from `docs/prd.md`.

## Capabilities

### New Capabilities

- `cli`: What every wtctl command shares: how a command line is accepted or
  rejected, the human and JSON output forms, the schema version, error codes
  and exit statuses. It also holds the commands that are about wtctl itself,
  starting with `version`. The behaviour of any other command belongs to that
  command's own capability.

### Modified Capabilities

None.

## Impact

- **Code:** `src/main.rs` loses the placeholder and hands over to the CLI.
  `src/cli/` gains argument parsing, the output code, the error type and the
  `version` command.
- **New crate:** `crates/wtctl-model`, the first crate in the workspace. It
  holds the error codes and the exit status each one maps to. The root
  `Cargo.toml` gains `members = ["crates/*"]`.
- **Dependencies:** `clap`, `serde`, `serde_json` and `thiserror`, and
  `snapbox` for tests only. The design justifies each.
- **Tests:** the first integration tests, in the root `tests/` folder. They
  run the compiled binary and compare its output with saved snapshots.
- **Public interface:** the JSON wrapper, the `usage` error code and the
  three exit statuses become part of the contract that is declared stable at
  1.0.

## Depends on

None.
