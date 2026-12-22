# Spec Delta

## ADDED Requirements

### Requirement: Renewing a resource
When `rotate` or `attach` replaces a generated value that belongs to a resource or that a
resource uses, the resource SHALL get the new value, and SHALL keep its data. So SHALL every
resource that uses an output of it. No other resource SHALL be touched.

#### Scenario: A new password
- **WHEN** a resource has a password that wtctl made, and `wtctl rotate` is run
- **THEN** the new password works, the old one does not, and the data is as before

#### Scenario: A value of a variable
- **WHEN** the variable `KEY` has a generated text, a resource uses it, and
  `wtctl rotate KEY` is run
- **THEN** the resource has the new text

### Requirement: A renewal that is cut short
A resource SHALL be unfinished from the moment its value is replaced until it has the new
one. When a command ends in between, the next `attach` SHALL finish it, and the data SHALL be
kept.

#### Scenario: Killed half-way
- **WHEN** `wtctl rotate` is killed after the values were replaced, and `wtctl attach` is run
- **THEN** the resource is ready with the new value, and its data is as before

#### Scenario: It cannot be reached
- **WHEN** `wtctl rotate` is run and the resource cannot be reached
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`

### Requirement: What rotate needs for resources
`rotate` SHALL replace nothing and fail with the error code `value_missing` when renewing a
resource needs a value that is missing or cannot be decrypted, other than those that it
replaces. It SHALL replace nothing, fail with the error code `resource_failed` and name
`wtctl attach` when a resource that needs a new value uses an output of an unfinished one that
is not renewed with it, or when the config, which has other settings for it or no longer has
it, is needed to tell its new value.

#### Scenario: The admin password is missing
- **WHEN** a resource needs `${vault.PG_ADMIN}`, that value was removed, and `wtctl rotate` is
  run
- **THEN** the command fails with the error code `value_missing`
- **AND** every generated value is the same as before

#### Scenario: The settings were changed
- **WHEN** a resource uses `KEY`, another of its settings is changed in the config, and
  `wtctl rotate KEY` is run before `wtctl attach`
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`
- **AND** every generated value is the same as before

#### Scenario: What it uses is unfinished
- **WHEN** `web` uses an output of `dev`, creating `dev` again was cut short, and
  `wtctl rotate --all` is run
- **THEN** the command fails with the error code `resource_failed`, and names `wtctl attach`
- **AND** every generated value is the same as before
