# Tasks

## 1. The settings

- [ ] 1.1 Add the module `postgres` with its settings, its outputs and its schema. Verify with a table of settings, with outputs for a socket, a name and an IPv6 address, and with the tests that compare the schema with the code.

## 2. The server

- [ ] 2.1 Run a program with input in `wtctl-exec`, and `psql` through it. Verify with a test that input arrives and output comes back, and with an integration test that a missing `psql` leaves the worktree unattached.
- [ ] 2.2 Check the server, and record where it is. Verify with tagged tests for a wrong port, a user with few rights, and a password that is missing.
- [ ] 2.3 Add `scripts/test-postgres.sh`, which runs the tagged tests against a container of their own, and shares its socket. Verify that the container is gone after a run that passes and after one that fails.

## 3. The database

- [ ] 3.1 Create the role and the database, and connect as the app does. Verify with tagged tests for two worktrees, for two databases in one environment, for a second run after each step was cut short, and for a server that only `psql` reaches, through its socket.
- [ ] 3.2 Remove both, and say what had to stay. Verify with tagged tests for an open connection, a database that is gone, one that the app created, and `cleanup` in another shell.
- [ ] 3.3 Renew the password. Verify with a tagged test that the data stays and the old password is refused, and that no password is in a message.
- [ ] 3.4 Rebuild a database whose settings changed while its role had to stay. Verify with a tagged test.

## 4. Documents

- [ ] 4.1 Show an example in `README.md`, with what an app has to read and the risk of the role. Verify by following it in a new repository, with a server in a container.
- [ ] 4.2 Correct PG-2, RES-7 and the known risks in `docs/prd.md`. Verify that the risks name the role.

## 5. Checks

- [ ] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `openspec validate --all --strict`. Verify that all four pass.
- [ ] 5.2 Run `scripts/test-postgres.sh`, and Clippy with the feature `test-postgres`. Verify that both pass, and that the tests leave no database or role on the server.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation, and
  after `add-resource-renewal` and `add-confirmation`.
- Running the tests on macOS is left for later. This change is verified on
  Linux only.
