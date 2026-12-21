# Tasks

## 1. The config

- [ ] 1.1 Let `namespaces` tell the forms apart in `Root::check`, with the messages of the design, and make `Config::included` a plain list. Verify with the tables: each row of the design's list of messages, and one problem for each.
- [ ] 1.2 Read a config with `namespace` and without `include`. Verify with a test that it gives the same namespaces as the one with `namespaces`, and that `says_the_same` holds for the two.
- [ ] 1.3 Change the schema, its descriptions and its first example. Verify that the tables agree with it, that `project` in an included config is marked as left to `validate`, and that the whole examples are valid.

## 2. The starter config

- [ ] 2.1 Change what `wtctl init` writes. Verify with the snapshot of the file, and that `validate` and the schema accept it.
- [ ] 2.2 Verify with an integration test that `wtctl env` prints a variable of a config in the short form, and that adding `include` adds the second app.

## 3. Documents and checks

- [ ] 3.1 Change CFG-3 in `docs/prd.md`: the root file declares every namespace, or each file declares the one in its folder and the root file lists the other folders. Verify that no other requirement names the old rule.
- [ ] 3.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-schema`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
