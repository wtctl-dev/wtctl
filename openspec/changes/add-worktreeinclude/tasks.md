# Tasks

## 1. The second source

- [ ] 1.1 Read `.worktreeinclude` from where the config in force came from. Verify through the binary with a file that differs between the base branch and the worktree, with and without `--config`.
- [ ] 1.2 Add it to the lists that `attach` copies, with `.worktreeinclude` as `from`. Verify through the binary with a comment, an exception, a file that both sources select, and a project without `copy`.
- [ ] 1.3 Warn when it cannot be read. Verify with a file that is a symbolic link, and that the `copy` of a namespace still counts.
- [ ] 1.4 Name `.worktreeinclude` in the description of `copy` in the schema. Verify that `wtctl schema` prints it.

## 2. Checks

- [ ] 2.1 Compare CAC-5 and CFG-1 in `docs/prd.md` with what was built. Verify that both hold.
- [ ] 2.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-copy`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
