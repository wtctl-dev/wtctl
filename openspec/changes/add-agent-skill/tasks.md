# Tasks

## 1. The skill

- [ ] 1.1 Add the crate `wtctl-skill` with the text, and its row in the table of `docs/constitution/rust.md`. Verify with a test of the front matter: the name, the length of the description, the mark, and no `allowed-tools`.
- [ ] 1.2 Add `Harness` and the list of supported ones, from which all other code takes the agents. Verify with a test that the names are unique and that agents with the same folder are grouped, and with a search that no other code file of wtctl names an agent, apart from tests.
- [ ] 1.3 Tell what is in a folder, and install and remove the skill there. Verify with a table of folders: empty, current, out of date, without the mark, a link, a file beside the skill, and one that is read-only.

## 2. The commands

- [ ] 2.1 Add `wtctl skill install --agents`, its output, and the error codes `skill_exists` and `skill_failed`. Verify through the binary, with snapshots of both forms: the first time, another agent later, run again, an unknown agent, no home folder, and a skill of somebody else, after which nothing has changed.
- [ ] 2.2 Add `wtctl skill remove` with `--agents` and `--all`. Verify through the binary: a shared folder, one without the skill, no flag, both flags, and `--all` beside a skill of somebody else.
- [ ] 2.3 Check every command in the text against the parser of the CLI. Verify that the test fails when a flag in the text is misspelt.

## 3. The list

- [ ] 3.1 Show the list with `dialoguer`, and apply what was ticked. Verify on a terminal: the first run with an agent that is found, ticking, unticking, nothing ticked, and an agent that came later.
- [ ] 3.2 Leave the list without a change, and fail without a terminal. Verify on a terminal that the escape key gives `not_confirmed`, and that Ctrl-C leaves the cursor visible. Verify without one that the message names `--agents`.
- [ ] 3.3 Name `wtctl skill install` in the output of `wtctl init`. Verify with snapshots with and without an installed skill, and for a config that was there already.

## 4. Documents and checks

- [ ] 4.1 Correct AGT-1 to AGT-4 and section 4 in `docs/prd.md`. Describe the commands in `README.md`, and correct its status, which says that nothing is usable. Verify that no document still says that the skill is committed.
- [ ] 4.2 Try the skill with Claude Code in a small project with a Postgres database, with two worktrees at the same time. Verify that each agent attaches, migrates and tests through wtctl without being told to, and that neither detaches on its own. Report what it did. Codex is not installed on the maintainer's machine, so say that it was not tried.
- [ ] 4.3 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
