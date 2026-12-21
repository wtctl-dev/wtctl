# Spec Delta

## MODIFIED Requirements

### Requirement: Missing vault values in attach
`attach` SHALL warn about each value of the vault that any namespace of the config
refers to and that is missing or cannot be decrypted, and SHALL name the command
that stores it. It SHALL succeed all the same, and SHALL NOT ask for a value. It
SHALL do so also in a worktree that is attached, where a value of the environment
SHALL count.

#### Scenario: A new clone
- **WHEN** the config refers to `STRIPE_KEY`, nothing is stored, and
  `wtctl attach` is run
- **THEN** the worktree is attached
- **AND** a line on standard error names `wtctl vault set STRIPE_KEY`

#### Scenario: Nothing is missing
- **WHEN** the vault has every value that the config refers to, or the config
  refers to none, and `wtctl attach` is run
- **THEN** nothing is printed on standard error

#### Scenario: Only the environment has it
- **WHEN** the project has no `STRIPE_KEY`, the environment has one, and
  `wtctl attach` is run again in its worktree
- **THEN** nothing is printed on standard error
