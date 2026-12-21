# Spec Delta

## ADDED Requirements

### Requirement: References to the vault
`${vault.NAME}` SHALL refer to the value `NAME` that the vault holds for the
project. `NAME` SHALL follow the rules for the characters in the name of a
variable. The config SHALL be valid whether or not there is such a value, and
`validate` SHALL say nothing about it.

#### Scenario: Nothing is stored
- **WHEN** a variable holds `${vault.STRIPE_KEY}`, the vault has no such value,
  and `wtctl validate` is run without a server
- **THEN** the command succeeds

#### Scenario: A part of a text
- **WHEN** a variable holds `https://user:${vault.TOKEN}@example.com`
- **THEN** the config is valid

#### Scenario: A name that no value can have
- **WHEN** a variable holds `${vault.stripe-key}`
- **THEN** the config is not valid

## MODIFIED Requirements

### Requirement: References
The text of a variable MAY hold references, any number of them and anywhere in
it. `${NAME}` SHALL refer to a variable of the same namespace,
`${namespace.NAME}` to one of the namespace with that name, `${environment.id}`
to the ID of the environment, `${shell.NAME}` to a variable of the shell, and
`${vault.NAME}` to a value of the vault. Every other text between `${` and `}`,
and a `${` without a `}`, SHALL make the config invalid.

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
