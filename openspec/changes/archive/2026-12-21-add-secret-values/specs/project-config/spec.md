# Spec Delta

## ADDED Requirements

### Requirement: The option secret
`secret` SHALL be `true` or `false`. Anything else SHALL make the config invalid.

#### Scenario: A secret text
- **WHEN** a variable holds `{ generate: text, length: 64, secret: true }`
- **THEN** the config is valid

#### Scenario: Another word
- **WHEN** a variable holds `{ generate: text, secret: yes }`
- **THEN** the config is not valid
- **AND** the message names the line, `true` and `false`

## MODIFIED Requirements

### Requirement: A variable with a generator
The value of a variable MAY be a generator in place of a text: settings that
hold the kind of the generator as `generate`, and the options of that kind. The
kind SHALL be `port`, whose one option is `range`, the name of a range, or
`text`, whose options are `length` and `secret`. A generator SHALL have the same
meaning in both forms of the config.

#### Scenario: A port
- **WHEN** a namespace declares `PORT: { generate: port }`
- **THEN** the config is valid

#### Scenario: A port in an included config
- **WHEN** an included config declares `PORT: { generate: port, range: web }`
- **THEN** the config is valid

#### Scenario: A text
- **WHEN** a namespace declares `SUBDOMAIN: { generate: text, length: 8 }`
- **THEN** the config is valid
