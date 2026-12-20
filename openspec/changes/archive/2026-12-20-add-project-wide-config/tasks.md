# Tasks

## 1. The config of a branch

- [x] 1.1 Add to the git module of `src/cli/` finding the commit of the base branch, in the repository or on `origin`, and reading configs from it. Verify through the commands in 1.2.
- [x] 1.2 Let every command that needs the config find it in the order of the design, and name files in git's form. Verify with integration tests for the scenarios of "Finding the config" and "The base branch that is asked", with a second repository as `origin`.

## 2. Another config

- [x] 2.1 Add the optional field to `environment.json`, and writing it anew for the same environment. Verify with a unit test that the choice and the ID survive, and that a file without the field can be read.
- [x] 2.2 Add `--config` and `--default-config` to `attach`, and `config` to the output of `attach` and `status`. Verify with integration tests for the scenarios of `environments`, and with snapshots of both forms.

## 3. What a person is told

- [x] 3.1 Let `validate` check the chosen file or the worktree's own, and say which config is in force. Verify with snapshot tests for a config that is the same, one that differs, and a broken one on the base branch.
- [x] 3.2 Name the base branch and `attach --config` in the message for a config that is not included. Verify with an integration test for an app that was added on a branch.
- [x] 3.3 Change the comment at the top of the config and the last line of `wtctl init` to say that a change takes effect on the base branch. Verify that the snapshots show it.
- [x] 3.4 Let `wtctl init` leave it at the config that the base branch has, or the branch that `--base-branch` names. Verify with an integration test on a branch from before the config.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-config-includes`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
