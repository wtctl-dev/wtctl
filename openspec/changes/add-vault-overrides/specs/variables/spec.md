# Spec Delta

## ADDED Requirements

### Requirement: An environment's own vault value that is unreadable
When the environment has a value of its own that cannot be decrypted, a reference
to it SHALL count as missing, also when the project has a value. The warning SHALL
name the commands that store the value again and that go back to the value of the
project.

#### Scenario: The key was lost and the project's value is back
- **WHEN** the server was started without its key, `wtctl vault set STRIPE_KEY` was
  run, and `wtctl env` is run in a worktree that had a value of its own
- **THEN** its output holds no variable that refers to `STRIPE_KEY`
- **AND** a line on standard error names
  `wtctl vault set STRIPE_KEY --environment` and
  `wtctl vault remove STRIPE_KEY --environment`

## MODIFIED Requirements

### Requirement: The value of the vault
A reference to the vault SHALL give the value that is stored for the environment
of the current worktree when the command is run, or that of the project when the
environment has none.

#### Scenario: Two namespaces
- **WHEN** `api` and `web` each hold `${vault.STRIPE_KEY}`
- **THEN** `wtctl env --namespace api` and `wtctl env --namespace web` print the
  same value

#### Scenario: A value that looks like a reference
- **WHEN** the value of the vault is `a${PORT}` and `wtctl env` is run
- **THEN** the value of the variable is `a${PORT}`

#### Scenario: The environment has its own
- **WHEN** a value is stored for the project and another one for the environment,
  and `wtctl exec` runs a program in its worktree
- **THEN** the program has the value of the environment

#### Scenario: Many long values
- **WHEN** a namespace refers to several values of the greatest length, which are more
  than 1 MiB together, and `wtctl env` is run
- **THEN** it prints all of them

#### Scenario: The worktree is detached meanwhile
- **WHEN** an environment has a value of its own, and is removed while `wtctl exec`
  reads the values
- **THEN** the command fails with the error code `not_attached`, and starts no program
