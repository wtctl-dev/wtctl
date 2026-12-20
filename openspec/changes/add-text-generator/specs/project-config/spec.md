# Spec Delta

## ADDED Requirements

### Requirement: The length of a text
`length` SHALL be a whole number from 1 to 1024, written in digits. Anything else
SHALL make the config invalid.

#### Scenario: A length of nothing
- **WHEN** a variable holds `{ generate: text, length: 0 }`
- **THEN** the config is not valid

#### Scenario: A word
- **WHEN** a variable holds `{ generate: text, length: long }`
- **THEN** the config is not valid
- **AND** the message names the line

### Requirement: An option of another kind
An option that one kind of generator has SHALL NOT be valid with another kind.

#### Scenario: A text with a range
- **WHEN** a variable holds `{ generate: text, range: web }`
- **THEN** the config is not valid

#### Scenario: A port with a length
- **WHEN** a variable holds `{ generate: port, length: 8 }`
- **THEN** the config is not valid

## MODIFIED Requirements

### Requirement: A variable with a generator
The value of a variable MAY be a generator in place of a text: settings that
hold the kind of the generator as `generate`, and the options of that kind. The
kind SHALL be `port`, whose one option is `range`, the name of a range, or
`text`, whose one option is `length`. A generator SHALL have the same meaning in
both forms of the config.

#### Scenario: A port
- **WHEN** a namespace declares `PORT: { generate: port }`
- **THEN** the config is valid

#### Scenario: A port in an included config
- **WHEN** an included config declares `PORT: { generate: port, range: web }`
- **THEN** the config is valid

#### Scenario: A text
- **WHEN** a namespace declares `SUBDOMAIN: { generate: text, length: 8 }`
- **THEN** the config is valid
