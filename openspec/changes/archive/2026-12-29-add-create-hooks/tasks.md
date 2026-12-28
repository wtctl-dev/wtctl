# Tasks

## 1. Finding the steps

- [x] 1.1 Add the module `hooks` to the orchestrator: the hooks as a type, the steps of each namespace in their order, and every mistake. Add the check for an executable file to `wtctl-platform`. Verify with a table of names, folders, links and files that are not executable, also for a name that differs in upper and lower case.
- [x] 1.2 Let `wtctl validate` list the steps and report mistakes, with the error code `hook_invalid`, and a step that git ignores. Verify in `tests/hooks.rs` with snapshots of both JSON forms.

## 2. What is due

- [x] 2.1 Add a version of the layout to `wtctl-registry`, with the hooks that have succeeded and the mark of new resources. Verify that recording a resource sets the mark, that renewing one does not, that finishing clears only the marks it is given, and that removing the environment leaves nothing.
- [x] 2.2 Add `ReadHooks`, `BeginHooks` and `FinishHooks` to the protocol and the client. Verify with a test of the server that all can be repeated, and that they say so when the environment is gone.

## 3. Running a step

- [x] 3.1 Let `exec` and `shell` set the four variables of the worktree, from the function that a step will use too. Verify in a linked worktree, the main checkout, a bare repository and without a branch, and that `env` and env files do not have them.
- [x] 3.2 Add to `wtctl-exec` a way to run a step in a folder, without input and with both streams on standard error. Verify that its exit status, a signal and a file without `#!` can be told apart.

## 4. Attach and lease

- [x] 4.1 Run `before-create` and `after-create` in `attach` when they are due, name each step on standard error, and list them in the JSON. Verify the order of steps, namespaces and resources, that a second `attach` runs none, and that a rebuilt resource runs those of its namespace only.
- [x] 4.2 Fail with `hook_failed`, keep the environment, and start again from the first step. Verify a failure at each of the two hooks, one in the second of two namespaces, an `attach` that was killed, and `WTCTL_NEW_RESOURCES` in both runs.
- [x] 4.3 Add `--no-hooks` to `attach` and `lease`, and refuse `attach`, `lease` and `detach` inside a step. Verify that the hooks stay due, and that a step which runs `wtctl attach` ends.
- [x] 4.4 Show in `wtctl status` which hooks are due. Verify after a failure, after `--no-hooks`, without hooks and with a config that cannot be used.

## 5. Checks

- [x] 5.1 Add a test to `tests/postgres.rs`: a step migrates and fills the database of each of two worktrees. Verify with `scripts/test-postgres.sh`.
- [x] 5.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and after `move-local-state`.
- Running the tests on macOS is left for later. This change is verified on Linux only.
