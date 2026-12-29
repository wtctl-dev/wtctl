# Tasks

## 1. Rebuilding

- [ ] 1.1 Add the resources that are inside of one that is removed to those that `attach` rebuilds. Verify with tests of the fake adapter for a server that is rebuilt, a database that takes its address from another one, one that moves away while its server leaves the config, and a server of the developer, where nothing else is rebuilt.
- [ ] 1.2 Verify with a test of the fake adapter that `attach` succeeds when it is run again after it failed between removing and creating.
- [ ] 1.3 Name the server as the reason in the output of `attach` and in the warning for a resource that was removed when `attach` fails. Verify with a test of the text and of the JSON.

## 2. With real programs

- [ ] 2.1 Add an integration test with a Postgres server in a Compose file: a port is added to `ports`, `attach` succeeds, `exec` reaches an empty database, and `after-create` has run again. Run it once while the environment is suspended too.

## 3. Documents

- [ ] 3.1 Say in the README, in the agent skill and in ENV-10 of `docs/prd.md` that a database goes with its server. Take the note about phase 3 out of "Attaching again" in `docs/design/resources.md`. Verify that the tests of the skill pass.

## 4. Checks

- [ ] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `openspec validate --all --strict`, and the tests with `test-compose` and `test-postgres`. Verify that all of them pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on Linux only.
