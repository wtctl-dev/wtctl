# Tasks

## 1. The types

- [x] 1.1 Add the name, the state, the uses and the record of a resource to `wtctl-model`, and let the owner of a generated value be a variable or a resource. Verify that the workspace builds and that every test passes unchanged.

## 2. The registry

- [x] 2.1 Add the step of the layout: the tables `resource` and `resource_secret`, and `generated_value` with its owner. Verify with the tests of the layout, and with one in which a variable and a resource cannot get the same port.
- [x] 2.2 Record, finish and forget a resource, with the values that it asks for. Verify with tests for the same password on a second request, two namespaces with the same name, no free port, a missing environment, and forgetting twice.
- [x] 2.3 Keep the secrets that a command supplies. Verify with tests that the text is not in the file, and that a lost key is reported for the one secret and not as a failure.
- [x] 2.4 List and read the resources of an environment. Verify with a test that the list holds no secret.
- [x] 2.5 Refuse to remove an environment with a resource that the caller does not name. Verify with a test in which one was recorded in between, and one in which all are named and nothing is left in the database.

## 3. The server

- [x] 3.1 Add the five requests and the error kind, and send an empty list with `RemoveEnvironment`. Verify that the integration tests for `detach` and `cleanup` pass unchanged.
- [x] 3.2 Correct GEN-1 in `docs/prd.md`. Verify that it names the values of resources.

## 4. Checks

- [x] 4.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
