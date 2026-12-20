# Spec Delta

## MODIFIED Requirements

### Requirement: The env command
`wtctl env` SHALL print the variables of one namespace, and no variable of
another. It SHALL change nothing, except that it makes generated values that are
missing or whose generator was changed.

#### Scenario: Two namespaces
- **WHEN** `app` declares `LOG_LEVEL: debug` and `web` declares
  `LOG_LEVEL: info`, and `wtctl env --namespace web` is run
- **THEN** the only value of `LOG_LEVEL` in the output is `info`

#### Scenario: A generated value
- **WHEN** `web` declares `PORT: { generate: port }` and
  `wtctl env --namespace web --json` is run
- **THEN** `data.variables` holds `PORT`, and its `value` is a string of digits
