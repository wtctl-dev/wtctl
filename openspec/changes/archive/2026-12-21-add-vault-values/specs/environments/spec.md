# Spec Delta

## ADDED Requirements

### Requirement: Missing vault values in attach
`attach` SHALL warn about each value of the vault that any namespace of the config
refers to and that is missing or cannot be decrypted, and SHALL name the command
that stores it. It SHALL succeed all the same, and SHALL NOT ask for a value. It
SHALL do so also in a worktree that is attached.

#### Scenario: A new clone
- **WHEN** the config refers to `STRIPE_KEY`, nothing is stored, and
  `wtctl attach` is run
- **THEN** the worktree is attached
- **AND** a line on standard error names `wtctl vault set STRIPE_KEY`

#### Scenario: Nothing is missing
- **WHEN** the vault has every value that the config refers to, or the config
  refers to none, and `wtctl attach` is run
- **THEN** nothing is printed on standard error

### Requirement: Warnings in the JSON of attach
In JSON, `data` of `wtctl attach` SHALL also hold `warnings`, a list of objects
with the strings `name`, the value of the vault that is missing, and `message`,
sorted by name. It is empty when there is nothing to warn about.

#### Scenario: A value of the vault is missing
- **WHEN** the config refers to `STRIPE_KEY` in two namespaces, nothing is stored,
  and `wtctl attach --json` is run
- **THEN** `data.warnings` holds one object whose `name` is `STRIPE_KEY`
