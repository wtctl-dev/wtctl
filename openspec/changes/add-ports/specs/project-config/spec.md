# Spec Delta

## ADDED Requirements

### Requirement: A variable with a generator
The value of a variable MAY be a generator in place of a text: settings that
hold the kind of the generator as `generate`, and the options of that kind. The
kind SHALL be `port`. Its one option is `range`, the name of a range. A
generator SHALL have the same meaning in both forms of the config.

#### Scenario: A port
- **WHEN** a namespace declares `PORT: { generate: port }`
- **THEN** the config is valid

#### Scenario: A port in an included config
- **WHEN** an included config declares `PORT: { generate: port, range: web }`
- **THEN** the config is valid

### Requirement: A generator wtctl cannot use
A config SHALL NOT be valid when a generator has no `generate`, when wtctl does
not know the kind, or when it holds an option that the kind does not have. This
SHALL hold for every command that needs the config, and not only for
`validate`.

#### Scenario: A kind that does not exist
- **WHEN** a variable holds `{ generate: prot }` and `wtctl env` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `prot` and the line

#### Scenario: An option that does not exist
- **WHEN** a variable holds `{ generate: port, secret: true }` and
  `wtctl attach` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `secret`

#### Scenario: No kind
- **WHEN** a variable holds `{ range: web }`
- **THEN** the config is not valid

### Requirement: Validating the name of a range
`wtctl validate` SHALL report a `range` that wtctl does not know as a problem,
and SHALL name the ranges there are. Every other command SHALL accept it.

#### Scenario: A misspelt range
- **WHEN** a variable holds `{ generate: port, range: wbe }` and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `wbe`, `web` and `database`

## MODIFIED Requirements

### Requirement: The variables of a namespace
`variables` SHALL hold values by name. A name SHALL consist of letters, digits
and underscores, SHALL NOT start with a digit, and SHALL NOT start with
`WTCTL_`, which is kept for wtctl. A value SHALL be a single text, number or
boolean, or a generator. Its text SHALL be taken as it is written. A variable
without a value SHALL be an error, and `""` is the empty value. So SHALL a value
that holds a NUL character, because no environment variable can hold one.

#### Scenario: A number keeps its form
- **WHEN** the config holds `VERSION: 1.10`
- **THEN** the value of `VERSION` is `1.10`

#### Scenario: A hash that looks like a number
- **WHEN** the config holds `COMMIT: 1234e567`
- **THEN** the value of `COMMIT` is `1234e567`

#### Scenario: A NUL character
- **WHEN** the config holds `A: "a\0b"`
- **THEN** the config is not valid

#### Scenario: No value
- **WHEN** the config holds `TOKEN:` with nothing after it
- **THEN** the config is not valid

#### Scenario: A list
- **WHEN** the value of a variable is a list
- **THEN** the config is not valid
