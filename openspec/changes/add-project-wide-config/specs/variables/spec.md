# Spec Delta

## ADDED Requirements

### Requirement: An app that the base branch does not have
When a command fails because the current folder holds a config that is not
included, and the config in force comes from a branch, the message SHALL name
that branch and `wtctl attach --config`.

#### Scenario: An app added on a feature branch
- **WHEN** a branch adds `apps/api` with a config and includes it, the base
  branch does not have it, and `wtctl env` is run in `apps/api`
- **THEN** the command fails with the error code `namespace_not_found`
- **AND** the message names the base branch and `wtctl attach --config`
