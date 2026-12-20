# Tasks

## 1. The config

- [x] 1.1 Give `Config` its root namespace, and remove what finds the namespace of a folder and a config that is not included. Verify that nothing in the workspace still uses them and Clippy passes.
- [x] 1.2 Refuse the name `root` for another folder, in both forms of the config. Verify with tests for each, and for `root` in `.`.
- [x] 1.3 Make `wtctl init` write `root`. Verify with the tests of `init`.

## 2. The commands

- [x] 2.1 Make `env`, `exec` and `shell` use the root namespace without `--namespace`. Verify with integration tests in the root, in the folder of another namespace and in any other folder, for a project without a root namespace, and for an app that only a branch has, with snapshots of the messages.
- [x] 2.2 Make `wtctl rotate` do the same, and add `--all`. Verify with integration tests for the root namespace, one value of it, `--all` with a namespace that was taken out, no root namespace, and `--all` with a variable or a namespace.
- [x] 2.3 Bring the help of the four commands in line, with the same words for the same flag. Verify by reading the help of each.

## 3. Documents

- [x] 3.1 Edit NS-4 and GEN-4 in `docs/prd.md`. Verify that no other document says that the folder selects a namespace.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-rotate`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
