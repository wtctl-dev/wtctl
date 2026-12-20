# Spec Delta

## ADDED Requirements

### Requirement: A config that is not included
When the current folder, or one between it and the folder of the namespace it
would belong to, holds a config that is not part of the project's config, the
command SHALL fail with the error code `namespace_not_found`. The message SHALL
name that file and `include`. With `--namespace`, this SHALL NOT be checked.

#### Scenario: A new app was not added to the list
- **WHEN** the root config has the namespace `app` with the folder `.`,
  `apps/api/wtctl.yaml` is not included, and `wtctl env` is run in `apps/api`
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names `apps/api/wtctl.yaml` and `include`

#### Scenario: The namespace is named
- **WHEN** `wtctl env --namespace app` is run in the same folder
- **THEN** it prints the variables of `app`
