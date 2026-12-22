# Spec Delta

## ADDED Requirements

### Requirement: Naming a variant
`env`, `exec` and `shell` SHALL accept `--variant <name>`, and SHALL then take that variant of the namespace that they
work on. Without the flag, they SHALL take the default values, also in a shell that `wtctl shell --variant` has opened.
In JSON, `data` of `env` SHALL hold `variant`, the name of the variant, or `null` without one.

#### Scenario: Running the tests
- **WHEN** `web` declares `LOG_LEVEL: debug` and its variant `test` declares `LOG_LEVEL: warn`, and
  `wtctl exec --namespace web --variant test printenv LOG_LEVEL` is run
- **THEN** `warn` is printed

#### Scenario: Without the flag
- **WHEN** the same is run without `--variant`
- **THEN** `debug` is printed

#### Scenario: The root namespace
- **WHEN** the root namespace has a variant `test`, and `wtctl env --variant test` is run in any folder of the worktree
- **THEN** it prints the variables of that variant

### Requirement: No such variant
When the namespace does not have the variant that `--variant` names, the command SHALL fail with the error code
`variant_not_found`, and SHALL NOT fall back to the default values. The message SHALL list the variants of the
namespace. When the config in force comes from a branch, it SHALL also name that branch and `wtctl attach --config`.

#### Scenario: A misspelt name
- **WHEN** `web` has only the variant `test`, and `wtctl exec --namespace web --variant tset npm test` is run
- **THEN** the command fails with the error code `variant_not_found`, and the message names `test`
- **AND** `npm test` is not run

#### Scenario: Another app has it
- **WHEN** `web` has a variant `test` and the root namespace has none, and `wtctl env --variant test` is run
- **THEN** the command fails with the error code `variant_not_found`

### Requirement: The variables of a variant
A variant SHALL have every variable of its namespace and those that only it lists. For a variable that it lists, its own
value SHALL count, and for every other one that of the namespace.

#### Scenario: Only one differs
- **WHEN** `web` declares `LOG_LEVEL: debug` and `REGION: eu`, and `test` declares `LOG_LEVEL: warn`
- **THEN** `wtctl env --namespace web --variant test` prints `LOG_LEVEL=warn` and `REGION=eu`

#### Scenario: A variable that only the variant has
- **WHEN** `test` declares `CI: 1`, and `web` has no such variable
- **THEN** `wtctl env --namespace web --variant test` prints it, and `wtctl env --namespace web` does not

#### Scenario: Another database
- **WHEN** `api` has the resources `dev` and `test`, `DATABASE_URL: ${resource.dev.URL}`, and a variant `test` with
  `DATABASE_URL: ${resource.test.URL}`
- **THEN** `wtctl exec --namespace api --variant test npm test` runs the tests with the second database

### Requirement: References in a variant
In every variable of a variant, also in one that it does not list, `${NAME}` SHALL give the value of the variant. A
reference that names a namespace SHALL give the value that it names, whichever variant is used.

#### Scenario: A text that the variant does not list
- **WHEN** `web` declares `HOST: localhost` and `URL: http://${HOST}`, and `test` declares only `HOST: 127.0.0.1`
- **THEN** `URL` is `http://127.0.0.1` in `test`, and `http://localhost` without a variant

#### Scenario: The default value of the same variable
- **WHEN** `web` declares `NAME: shop`, and `test` declares `NAME: ${web.NAME}-test`
- **THEN** `NAME` is `shop-test` in `test`

#### Scenario: Another app is not switched
- **WHEN** `web` declares `API_URL: http://localhost:${api.PORT}`, both `api` and `web` have a variant `test`, and
  `wtctl env --namespace web --variant test` is run
- **THEN** `API_URL` has the default port of `api`

### Requirement: Warnings about a variant
A warning about a variable that is not set in a variant SHALL name the variable with its namespace and the variant.

#### Scenario: A key is missing in the variant
- **WHEN** `STRIPE_KEY` of `web.test` holds `${vault.STRIPE_TEST_KEY}`, nothing is stored, and
  `wtctl env --namespace web --variant test` is run
- **THEN** a line on standard error names `web.test.STRIPE_KEY` and `wtctl vault set STRIPE_TEST_KEY`
