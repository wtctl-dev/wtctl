# Tasks

## 1. The parts

- [ ] 1.1 Add `stop` to `Adapter` and `Adapters`, with a constant that says whether a kind can stop, and implement it for `compose`. Verify with a Compose test that the containers have stopped, that the volumes are there, and that it succeeds twice and without the worktree.
- [ ] 1.2 Add `resume` to both, and implement it for `compose`. Verify with a Compose test that the same containers run after the Compose file has changed, and that deleted ones are created again.
- [ ] 1.3 Record the suspension of an environment in the registry, with the requests that begin, finish and end it, and return it with the environment. Verify with registry tests that a second beginning keeps the time of the first and makes a finished one unfinished, and that nothing of it stays when the environment is removed.
- [ ] 1.4 Add the lock of an environment to `wtctl-platform`, which waits or tries, which the programs that its holder starts hold too, and which the server deletes with the environment. Verify with a test that a second holder waits, and gets it when the first and its programs have ended.

## 2. Suspend and resume

- [ ] 2.1 Stop the resources of an environment in the orchestrator, in reverse order. Verify with orchestrator tests that one that fails does not keep the others running, that the suspension is unfinished then, and that the next run finishes it.
- [ ] 2.2 Resume an environment in the orchestrator, from the records alone. Verify with orchestrator tests that it starts in order, passes over an unfinished resource and one without a namespace, and that the suspension stays, unfinished, when one cannot be started.
- [ ] 2.3 Add the command `suspend` with its two forms of output. Refuse it in a step of a hook and during `detach`. Verify with integration tests for an environment with nothing to stop, for a worktree that is not attached, and for both refusals.
- [ ] 2.4 Suspend the worktree of a branch, and all others with `--others`. Verify with integration tests for a branch that no worktree has and for `--others` without any other environment, and with a Compose test that `--others` leaves the current worktree alone and goes on when one fails.

## 3. The other commands

- [ ] 3.1 Resume in `exec`, `shell` and `rotate`, and in `detach` before its steps. Verify with Compose tests that a program finds its data at the same port, that two `exec` at once both succeed, and that `suspend` does not wait for a program that `exec` runs.
- [ ] 3.2 Hold the lock in `attach`, `lease` and `rotate` while they change resources, and in `detach` and `cleanup` while they remove them. End the suspension in `attach`. Verify with a Compose test that a step that calls `wtctl exec` does not wait for good, and with an orchestrator test that nothing is left behind when an environment is removed while it is resumed.
- [ ] 3.3 Show the suspension in `status`, `status --all` and `server environments`, and warn in `env`, apart from the variables without a value. Show the last use of each worktree in `status --all`, which `suspend` does not change. Verify with an integration test of each.

## 4. Documents

- [ ] 4.1 Describe suspending in the README and in the agent skill, and `stop` and `resume` in `docs/design/resources.md`. Correct there what it says about two commands at once, for which there is a lock now, and about `exec`, which starts resources that are suspended. Correct RES-2 in `docs/prd.md`, and in `openspec/config.yaml` and `src/server/mod.rs` that the server suspends. Verify that each names the same commands.

## 5. Checks

- [ ] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.
- [ ] 5.2 Run the Compose and the Postgres tests. Verify that both pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on Linux only.
