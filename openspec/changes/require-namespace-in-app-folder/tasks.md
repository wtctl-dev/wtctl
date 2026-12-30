# Tasks

## 1. The check

- [ ] 1.1 Find the namespace of a folder in `wtctl-config`. Verify with tests for a folder below an app, one app inside another, and names that begin alike.
- [ ] 1.2 Add the error code `namespace_required`, and fail with it in `env`, `exec`, `shell` and `rotate`. Verify through the binary that no program is run, no value is replaced, and a suspended environment stays suspended.
- [ ] 1.3 Verify by hand that a step of a hook without the flag makes `wtctl attach` fail with this message, and that a project with one app asks git for nothing more than before.

## 2. Documents

- [ ] 2.1 Correct the help of `--namespace`, the README, and the pages "Namespaces", "Hooks" and "Commands". Verify that no text still says that wtctl takes the root namespace in every folder, and with `pnpm run check` in `website/`.
- [ ] 2.2 Correct the agent skill. Verify by reading it against the specs.
- [ ] 2.3 Edit NS-4 in `docs/prd.md`. Verify by reading it against the proposal.

## 3. Checks

- [ ] 3.1 Run the checks in `AGENTS.md`, `scripts/test-postgres.sh`, the Compose tests and `scripts/test-apps.sh`. Verify that all pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
