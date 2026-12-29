# Tasks

## 1. The README

- [x] 1.1 Add a section on hooks to `README.md`: the layout, what each hook is for, the variables, when the create hooks run again, what a failure does, and `--no-hooks`. Correct the places that call hooks planned or tell the reader to migrate by hand. Verify by following the section in a new repository with two worktrees.
- [x] 1.2 Add the rule that every step has to be safe to run twice, with its reason and the examples of the design. Verify by running every example twice against Postgres in Docker, the one for a dump also after a restore that was cut short and in a database with other data.

## 2. The skill

- [x] 2.1 Add a section on hooks to the skill: writing a step, choosing the hook, running it twice, and what to do when one fails. Verify with the test that every command and flag in the skill exists.
- [x] 2.2 Correct what the skill says about a new database. Verify that it no longer tells an agent to migrate where a hook has done it.
- [x] 2.3 Give a coding agent a project without hooks and the task of having each new worktree seeded. Verify that its steps keep the rule, and correct the text where they do not.

## 3. Documents and checks

- [x] 3.1 Verify that `docs/prd.md` agrees with what was built, and correct "Phase 2 in detail", which says that there are no hooks yet.
- [x] 3.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and after `add-destroy-hooks`.
