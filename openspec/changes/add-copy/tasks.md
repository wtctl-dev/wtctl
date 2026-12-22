# Tasks

## 1. The config

- [ ] 1.1 Read `copy` in a namespace, in an included config and at the top of a root config, into a list of `Pattern`. Verify with the table of configs: each rule for a pattern, a single text, and `copy` beside `namespaces` and without `namespace`.
- [ ] 1.2 Give a pattern the form that starts at the root. Verify with a table: with and without a `/`, an exception, the root namespace, and a folder with a `*` in its name.
- [ ] 1.3 Describe `copy` in the schema, with an example and the note about caches that hold absolute paths. Verify that the tests that compare the schema with the code pass.

## 2. Finding the items

- [ ] 2.1 Let `wtctl-exec` run a program in a folder with input of any bytes. Verify with a test that sends back what it got.
- [ ] 2.2 Find the main checkout. Verify with tests in the main checkout, a linked worktree, and a worktree of a bare repository.
- [ ] 2.3 Find the items of a list, and join those of all lists. Verify against a real repository: a folder with a tracked file, a folder that is not ignored itself, an exception in another list, one item of two lists, and a name with a line break.

## 3. Copying

- [ ] 3.1 Clone a file in `wtctl-platform`, with the full copy where that fails. Verify with a test of content and permissions, and by hand on Btrfs that the clone takes no space.
- [ ] 3.2 Copy an item through `.wtctl/copies` in `orchestrator::copying`: the folders first, then the files, four at a time. Verify with tests for times, permissions, a folder that is not writable, links, a socket, a worktree and a clone inside, an item that is there already, and many files in nested folders.
- [ ] 3.3 Handle what goes wrong. Verify with tests for a link on the way, a file that cannot be read, a source file that is gone, and leftovers of an earlier run.

## 4. Attach

- [ ] 4.1 Copy at the end of `attach`, and report `copies`, the warnings and the start of each folder. Verify through the binary with two namespaces, a second `attach`, the main checkout and a bare repository, and with a snapshot of the JSON.

## 5. Checks

- [ ] 5.1 Compare `docs/prd.md` with what was built: CAC-1 to CAC-4, CFG-1 and section 9. Verify that each still holds.
- [ ] 5.2 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
