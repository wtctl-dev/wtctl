# Spec Delta

## MODIFIED Requirements

### Requirement: JSON output is wrapped
Every JSON document SHALL be an object that holds `schema_version` and
exactly one of `data` and `error`. On success it SHALL hold `data`, an object
with the command's result. On failure it SHALL hold `error`. Every key wtctl
writes SHALL be in lower case, with words joined by underscores, except inside
of a JSON Schema, whose keys are those of that standard.

#### Scenario: A command succeeds
- **WHEN** a command succeeds with `--json`
- **THEN** the document holds `schema_version` and `data`, and no `error`

#### Scenario: A command fails
- **WHEN** a command fails with `--json`
- **THEN** the document holds `schema_version` and `error`, and no `data`

#### Scenario: A JSON Schema in the output
- **WHEN** `wtctl schema --json` is run
- **THEN** `data.schema` holds the key `additionalProperties`
