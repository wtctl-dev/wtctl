# Tasks

## 1. The vault

- [x] 1.1 Add the module `vault` to `wtctl-registry` with sealing and opening of values, and take the crate `wtctl-vault` out of `docs/constitution/rust.md`. Verify with tests for a value that comes back, one that was changed, one of another key, and two equal values.
- [x] 1.2 Read the key file, and create it when it is missing. Verify with tests for a missing, a good, a half and an unreadable file, and for its mode.
- [x] 1.3 Open the vault in `Registry::open`, before the database. Verify with integration tests that `vault.key` is there after the first start, and that a file without a key makes `wtctl server` fail with `server_start_failed` and stays unchanged.

## 2. The option

- [x] 2.1 Add `secret` to the generator `text` in `wtctl-model` and `wtctl-config`, and to the schema. Verify with the table of configs: `true`, `false`, `yes`, an empty value, and a port with the option.

## 3. Secret texts

- [x] 3.1 Add the step of the layout, and store secret texts encrypted. Verify with tests that the text is not in the file, that a changed `secret` replaces the value, and that `secret: false` changes nothing.
- [x] 3.2 Make a value again when it cannot be decrypted, and write that to the log. Verify with a test that ports and other texts stay, and one in which the key comes back.
- [x] 3.3 Leave secrets out of the answer to `list_values`. Verify with a test that `status` still names one that is left behind.
- [x] 3.4 Verify with an integration test that `exec` gets the same secret after the server is started again, and another one after `vault.key` was deleted.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
