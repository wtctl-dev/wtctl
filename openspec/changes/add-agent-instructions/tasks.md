# Tasks

## 1. The instruction files

- [x] 1.1 Add the block to one file, in a module of its own: a new file, an existing one with either line ending and with or without a last line break, and one that has the block. Verify with tests that what was there stays byte for byte, and that nothing is left of a write that fails.
- [x] 1.2 Choose the files: `AGENTS.md` always, and `CLAUDE.md` and `.claude/CLAUDE.md` when they are there and do not import it. Verify with tests for each form of the import, one in backticks, a link in each direction, and a link to something else.

- [x] 1.3 Leave a file in UTF-16 alone, and give no warning for a link behind which the block is. Verify with a test for each.

## 2. Init

- [x] 2.1 Add the block in `init`, for a new config and for one that is there in the worktree, with `--no-agent-instructions`. Verify with integration tests for both, for the flag, for a second run that changes nothing, and for a config that is only on the base branch.
- [x] 2.2 Report the files and the warnings in both forms of the output. Verify with integration tests, also for a file that cannot be written.

- [x] 2.3 Leave a `CLAUDE.md` alone that git ignores, and warn when git ignores `AGENTS.md`. Verify with an integration test.

## 3. Documents

- [x] 3.1 Describe the block in the README, under "Teach your coding agents": the flag, the setting of Gemini CLI, and the files that keep an agent from reading `AGENTS.md`.
- [x] 3.2 Correct `docs/prd.md`: add AGT-8, extend CFG-9 and "Setting up a project", move POOL-10 to the direction, and take `add-claude-worktree-hooks` out of phase 4. Add the exception to `docs/constitution/product-principles.md` and `openspec/config.yaml`.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.
- [x] 4.2 Run `wtctl init` in a scratch project, start one installed agent in a new worktree of it, and ask it to run the tests. Verify that it runs `wtctl attach` first.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on Linux only.
