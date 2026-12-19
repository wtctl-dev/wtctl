# Tasks

## 1. Workspace

- [ ] 1.1 Create `crates/wtctl-model` with the error code type: the code `usage`, its text and its exit status. Add `members = ["crates/*"]` to the root `Cargo.toml` and remove the comment that says a later change adds it. Verify that `cargo build --workspace` builds both packages.
- [ ] 1.2 Add `clap`, `serde`, `serde_json`, `thiserror` and `snapbox` to `[workspace.dependencies]`, each with only the features this change uses, and take them in the packages that need them. Verify that `cargo build --workspace --locked` succeeds with the updated `Cargo.lock`.

## 2. Errors and output

- [ ] 2.1 Add the CLI's error type with `thiserror`, with the usage error as its one variant, and the exhaustive mapping from a variant to its error code. Verify that Clippy passes with `-D warnings`.
- [ ] 2.2 Add the output code in `src/cli`: it writes a result as text, as JSON and as formatted JSON, writes a failure in both forms, and returns the exit status. Verify that Clippy passes and that no lint exception for printing exists outside the output code.

## 3. The command line and `version`

- [ ] 3.1 Define the command line with `clap`: the global `--json` and `--formatted` flags, the `--version` and `-V` flag, and the `version` command, with the parser's own printing, exiting, colour and version flag switched off. Make `main` hand over to the CLI and return its status, and remove the placeholder. Verify that `wtctl --help` lists `version` and exits with status 0.
- [ ] 3.2 Add the `version` command with its result in both forms. Verify with snapshot tests in `tests/` for `wtctl version`, `wtctl version --json`, `wtctl version --json --formatted` and `wtctl --version --json`, with the package version inserted by the test.
- [ ] 3.3 Turn a parser error into the usage error: choose the form from the raw arguments before any `--`, split the parser's text into message and hint, and handle `wtctl` with no command. Verify with snapshot tests for an unknown command in both forms, `--formatted` without `--json`, and no command in both forms, each checking the stream and exit status 2.

## 4. Checks

- [ ] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change in the pull request that implements it, so the specs
  and the code on `main` do not disagree.
