# Tasks

## 1. Before anything else

- [x] 1.1 Try the commands of the design by hand with two projects of one file: `up` with the second file, `up` after a stop and after a change, and `down` without a file, with a volume in use and with a fixed name in the folder. Verify that each does what the design says, and correct the design where not.

## 2. The settings

- [x] 2.1 Let a reference name an output with two parts. Verify with the tables of valid and invalid references.
- [x] 2.2 Add the module `compose` with its settings, its outputs and its schema. Verify with a table of settings, and with the tests that compare the schema with the code.

## 3. The services

- [x] 3.1 Check Docker Compose, its version and the engine, and record the engine. Verify with an integration test for a missing `docker`, and tagged tests for an engine that does not answer.
- [x] 3.2 Write the second file from what `config` says. Verify with a table of Compose files: ports, fixed names, external volumes, `include`, profiles and built images.
- [x] 3.3 Create the services with the values of the shell, of `.env` and of `environment`. Verify with tagged tests for two worktrees and for the order of the values.
- [x] 3.4 Name the service that does not start, and the command for its logs. Verify with tagged tests for one that ends at once, one that ends later, one that is started again and again and one that is not healthy, and that no secret is in the message.
- [x] 3.5 Start and renew the services. Verify with tagged tests that stopped ones run again, that it fails when all of them are gone, that another image and another value of `environment` keep the data, that nothing else is replaced, and that `rotate` hands over the new value.
- [x] 3.6 Remove everything, and say what had to stay. Verify with tagged tests for a deleted worktree, another shell, a volume in use, and the developer's own project of the same file.

## 4. Documents

- [x] 4.1 Show an example in `README.md`, with the logs, the limits and the password that only an empty volume takes. Add containers to the skill. Verify by following the example in a new repository with two worktrees.
- [x] 4.2 Correct DKR-1, DKR-3, PG-5 and the open question in `docs/prd.md`, the section on containers in `docs/design/resources.md`, and the table of test features in `docs/constitution/rust.md`. Verify that they agree with the specs.

## 5. Checks

- [x] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`, and then Clippy and the tests with the feature `test-compose`. Verify that all pass, and that the engine has nothing left of the tests.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and after `copy-before-resources` and `add-resource-start`.
- Running the tests on macOS is left for later. This change is verified on Linux only.
