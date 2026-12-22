# Spec Delta

## ADDED Requirements

### Requirement: The files of a variant
`attach` and `rotate` SHALL also write each file that the `env_files` of a variant names. It SHALL hold every variable
that the variant has, as `wtctl exec --variant` gives them, also those that the variant does not list. All other
rules for env files SHALL hold for it. The files of the namespace SHALL hold no value of a variant.

#### Scenario: A file for tests
- **WHEN** `web` in `apps/web` has `env_files: [.env]`, `LOG_LEVEL: debug` and `REGION: eu`, its variant `test` has
  `env_files: [.env.test]` and `LOG_LEVEL: warn`, and `wtctl attach` is run
- **THEN** `apps/web/.env.test` holds `LOG_LEVEL=warn` and `REGION=eu`
- **AND** `apps/web/.env` holds `LOG_LEVEL=debug` and `REGION=eu`

#### Scenario: A variant without files
- **WHEN** `web` has `env_files: [.env]`, and its variant `test` has no `env_files`
- **THEN** `wtctl attach` writes no file for `test`

## MODIFIED Requirements

### Requirement: Env files in the output
In JSON, `data` of `attach` and `rotate` SHALL also hold `env_files`, a list of objects with the strings `path`,
`namespace` and `action`, and with `variant`, a string or `null`. It SHALL be sorted by `path`, which starts at the
root of the worktree. `action` is `written` or `kept`. The human form SHALL name each one that was written. Neither
SHALL hold a value.

#### Scenario: One is new and one is there
- **WHEN** `apps/api/.env` is right already, `apps/web/.env.local` is missing, and `wtctl attach --json` is run
- **THEN** `data.env_files` holds the first with the action `kept`, and the second with `written`
