# Tasks

## 1. What is there already

- [x] 1.1 Let the functions in `src/cli/git` that ask about a worktree take its folder, and split `attach` into the command and the part that takes a root. Verify that all tests pass unchanged.
- [x] 1.2 Let the removal of `.wtctl` keep `worktrees`, `pool.json` and `pool.lock`, and `.gitignore` with them. Verify with a unit test for what stays and what goes, and through the binary that `detach` in the main checkout leaves a worktree in `.wtctl/worktrees` with its uncommitted changes.

## 2. The setting

- [x] 2.1 Read `worktree_folder` in a root config of both forms, and describe it in the schema with an example. Verify with the table of configs, against the schema too, for each rule and for an included config.

## 3. The pool

- [x] 3.1 Add the lock for a worktree to `wtctl-platform`, and the mark with its file number and `free_at` to `src/cli/pool`. Verify with unit tests for a second lock, and for a copied mark that does not count.
- [x] 3.2 Tell whether a worktree has unfinished work, and which. Verify with a table: a changed file, a new file, an ignored file, untracked files switched off, a rebase that has stopped, a commit on no branch, and a branch that was deleted after the worktree was let go.

## 4. The commands

- [x] 4.1 Add `wtctl lease <branch>` for a new worktree and a new, a local or a remote branch, in the default folder or that of the setting, with its output. Verify through the binary, from the main checkout and from a linked worktree, with snapshots of the JSON.
- [x] 4.2 Add `--from` and the errors `branch_exists`, `branch_not_found`, `branch_in_use` and `no_main_checkout`, and refuse a base branch without a config. Verify each through the binary, and that it left no branch and no worktree.
- [x] 4.3 Take a free worktree before creating one, that with the branch first, and go back when `lease` fails without an environment. Verify through the binary: an ignored folder that is still there, two leases at once with one free worktree, a missing server, and a resource that fails.
- [x] 4.4 Let `detach` let go of the branch, name unfinished work in its question, warn with `--yes`, and report `pool`. Verify through the binary, on a terminal too, and that a worktree of another tool keeps its branch.
- [x] 4.5 Show `pool` in `status` and `status --all`. Verify with a pool that has a leased, a free and an unfinished worktree, and a snapshot of the JSON.

## 5. Documents and checks

- [x] 5.1 Say in the skill when to lease, and to commit before `detach`. Show leasing in `README.md`, with `git clean -ffdx`, `node_modules` and `worktree_folder`, and correct its roadmap. Correct `docs/prd.md` as the proposal says. Verify that the test for the commands in the skill passes, and that no document names `wtctl return` or a hook for lease or return.
- [x] 5.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `scripts/test-postgres.sh` and `openspec validate --all --strict`. Verify that all five pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
