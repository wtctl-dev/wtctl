# variables Specification Delta

## MODIFIED Requirements

### Requirement: Warnings in the JSON of env
In JSON, `data` of `wtctl env` SHALL also hold `warnings`, a list of objects with
the strings `name` and `message`. The name is that of the variable that is not set, or
`environment` when the environment is suspended. The list is empty when there is nothing
to warn about.

#### Scenario: A key is missing, in JSON
- **WHEN** `STRIPE_KEY` is not set because of the shell, and `wtctl env --json`
  is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`
- **AND** `data.variables` holds no `STRIPE_KEY`
