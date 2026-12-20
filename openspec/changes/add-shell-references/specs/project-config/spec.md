# Spec Delta

## ADDED Requirements

### Requirement: References to the shell
`${shell.NAME}` SHALL refer to the variable `NAME` of the environment that the
command was started with. `NAME` SHALL follow the rules for the characters in
the name of a variable. The config SHALL be valid whether or not there is such a
variable, and `validate` SHALL say nothing about it.

#### Scenario: A variable that nobody has
- **WHEN** a variable holds `${shell.NO_SUCH_VARIABLE}` and `wtctl validate` is
  run
- **THEN** the command succeeds

#### Scenario: A variable that adds to its own
- **WHEN** `NODE_OPTIONS` holds `${shell.NODE_OPTIONS} --trace-warnings`
- **THEN** the config is valid, because this is not a circle

### Requirement: Advice for a variable of the shell
When a reference names a variable that the namespace does not have, and the
shell has one of that name, the message SHALL name the form with `shell.`.

#### Scenario: The prefix was forgotten
- **WHEN** a variable holds `${HOME}`, the namespace declares no `HOME`, and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `${shell.HOME}`

## MODIFIED Requirements

### Requirement: References
The text of a variable MAY hold references, any number of them and anywhere in
it. `${NAME}` SHALL refer to a variable of the same namespace,
`${namespace.NAME}` to one of the namespace with that name, `${environment.id}`
to the ID of the environment, and `${shell.NAME}` to a variable of the shell.
Every other text between `${` and `}`, and a `${` without a `}`, SHALL make the
config invalid.

#### Scenario: A reference to another namespace
- **WHEN** `web` declares `API_URL: http://localhost:${api.PORT}` and `api`
  declares `PORT`
- **THEN** the config is valid

#### Scenario: A default as in a shell
- **WHEN** a variable holds `${PORT:-3000}`
- **THEN** the config is not valid

#### Scenario: No end
- **WHEN** a variable holds `http://${HOST`
- **THEN** the config is not valid
