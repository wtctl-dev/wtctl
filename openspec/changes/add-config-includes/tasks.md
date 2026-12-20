# Tasks

## 1. The config

- [ ] 1.1 Split reading in `wtctl-config` into getting the text of a file and applying the rules to it, as the design says. Verify that the tests of `add-namespaces` pass unchanged.
- [ ] 1.2 Read `include`, `namespace` and `variables` of the second form, combine the files, and check the rules of both forms. Verify with further rows in the table of configs, one for each rule, and a unit test that the same project in both forms gives the same namespaces.
- [ ] 1.3 Let `validate` check every file. Verify with a snapshot test with problems in two included configs, run in a folder below the root.

## 2. Choosing a namespace

- [ ] 2.1 Refuse a folder whose config is not included, unless `--namespace` is given. Verify with integration tests for both scenarios of `variables`.

## 3. Checks

- [ ] 3.1 Say in `README.md` that each app can keep a config of its own. Verify by reading the rendered section.
- [ ] 3.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-namespaces`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
