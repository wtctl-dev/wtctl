# Spec Delta

## ADDED Requirements

### Requirement: The value of the vault
A reference to the vault SHALL give the value that is stored for the project when
the command is run.

#### Scenario: Two namespaces
- **WHEN** `api` and `web` each hold `${vault.STRIPE_KEY}`
- **THEN** `wtctl env --namespace api` and `wtctl env --namespace web` print the
  same value

#### Scenario: A value that looks like a reference
- **WHEN** the value of the vault is `a${PORT}` and `wtctl env` is run
- **THEN** the value of the variable is `a${PORT}`

### Requirement: A vault value that is missing
When the vault has no value that a reference names, or cannot decrypt it, `env`,
`exec` and `shell` SHALL treat the variable that holds the reference, and any that
refers to it, as they do when a variable of the shell is missing.

#### Scenario: A key was never stored
- **WHEN** `STRIPE_KEY` holds `${vault.STRIPE_KEY}`, nothing is stored, and
  `wtctl exec npm test` is run
- **THEN** `npm test` is run without a `STRIPE_KEY`

#### Scenario: The key of the vault was lost
- **WHEN** a value is stored, the server is started without its key, and
  `wtctl env` is run
- **THEN** the command succeeds, and its output holds no variable that refers to
  the value

## MODIFIED Requirements

### Requirement: Nothing in place of a missing value
When the config declares a variable that is not set because a value of the shell or
of the vault is missing, `exec` and `shell` SHALL start the program without a
variable of that name, also when they were started with one.

#### Scenario: The shell has another value
- **WHEN** `DATABASE_URL` holds `${shell.DEV_DB}`, the shell has no `DEV_DB` but
  a `DATABASE_URL` of its own, and a program is run through `wtctl exec`
- **THEN** the program has no `DATABASE_URL`

#### Scenario: The shell has a key that the vault does not have
- **WHEN** `STRIPE_KEY` holds `${vault.STRIPE_KEY}`, nothing is stored, the shell
  has a `STRIPE_KEY`, and a program is run through `wtctl exec`
- **THEN** the program has no `STRIPE_KEY`

### Requirement: The warning about a missing value
`env`, `exec` and `shell` SHALL warn about each variable of the namespace that
they do not set. The warning SHALL name the variable with its namespace, and the
variable that the shell does not have or the value that the vault does not have.
For a value of the vault, it SHALL name the command that stores it. They SHALL NOT
warn about a namespace that they do not use.

#### Scenario: A key is missing
- **WHEN** `STRIPE_KEY` of `web` holds `${shell.MY_STRIPE_KEY}`, the shell has no
  such variable, and `wtctl exec --namespace web npm test` is run
- **THEN** `npm test` is run
- **AND** a line on standard error names `web.STRIPE_KEY` and `MY_STRIPE_KEY`

#### Scenario: Another app
- **WHEN** only `api` refers to a variable that is missing, and
  `wtctl exec --namespace web npm test` is run
- **THEN** there is no warning

#### Scenario: A value of the vault is missing
- **WHEN** `STRIPE_KEY` of `web` holds `${vault.PAYMENT_KEY}`, nothing is stored,
  and `wtctl env --namespace web` is run
- **THEN** a line on standard error names `web.STRIPE_KEY` and
  `wtctl vault set PAYMENT_KEY`
