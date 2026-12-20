# Spec Delta

## ADDED Requirements

### Requirement: References
The text of a variable MAY hold references, any number of them and anywhere in
it. `${NAME}` SHALL refer to a variable of the same namespace,
`${namespace.NAME}` to one of the namespace with that name, and
`${environment.id}` to the ID of the environment. Every other text between `${`
and `}`, and a `${` without a `}`, SHALL make the config invalid.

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

### Requirement: A dollar sign that is no reference
`$${` SHALL stand for the text `${`. Any other `$` that is not followed by `{`
SHALL be taken as it is written.

#### Scenario: A password with dollar signs
- **WHEN** a variable holds `pa$$word$`
- **THEN** its value is `pa$$word$`

#### Scenario: The text of a reference
- **WHEN** a variable holds `$${PORT}`
- **THEN** its value is `${PORT}`

### Requirement: References to something that does not exist
A config SHALL NOT be valid when a variable refers to a namespace or a variable
that the config does not have. The message SHALL name the reference.

#### Scenario: A misspelt variable
- **WHEN** `web` holds `${api.PROT}` on line 12, `api` has no such variable, and
  `wtctl env --json` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the problem names `api.PROT`, and its `line` is `12`

#### Scenario: A variable that only the shell has
- **WHEN** a variable holds `${HOME}`, the namespace declares no `HOME`, and the
  shell has one
- **THEN** the config is not valid

### Requirement: References in a circle
A config SHALL NOT be valid when a variable refers to itself, directly or
through others, in whichever namespaces and files they are. The message SHALL
name every variable of the circle in order. This SHALL hold for every command
that needs the config.

#### Scenario: A circle through two namespaces
- **WHEN** `api.HOST` refers to `api.BASE_URL`, that to `web.API_URL`, and that
  to `api.HOST`, and `wtctl exec` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the three variables in this order

#### Scenario: A variable refers to itself
- **WHEN** `PORT` holds `${PORT}`
- **THEN** the config is not valid

#### Scenario: Two ways to the same variable
- **WHEN** `A` refers to `B` and `C`, and both refer to `D`
- **THEN** the config is valid

### Requirement: Names that no namespace can have
A namespace SHALL NOT have one of these names, which are kept for references:
`environment`, `env`, `shell`, `project`, `worktree`, `namespace`, `resource`,
`vault`, `secret` and `wtctl`. This SHALL hold in both forms of the config. The
message SHALL say that the name is kept, and that the folder can stay as it is.

#### Scenario: A namespace with such a name
- **WHEN** a namespace is called `shell` and has the folder `apps/shell`
- **THEN** the config is not valid
- **AND** the message names `shell`

#### Scenario: A name that holds one of them
- **WHEN** a namespace is called `shell-app`
- **THEN** the config is valid

## MODIFIED Requirements

### Requirement: The variables of a namespace
`variables` SHALL hold values by name. A name SHALL consist of letters, digits
and underscores, SHALL NOT start with a digit, and SHALL NOT start with
`WTCTL_`, which is kept for wtctl. A value SHALL be a single text, number or
boolean, or a generator. Its text SHALL be taken as it is written, apart from
references. A variable without a value SHALL be an error, and `""` is the empty
value. So SHALL a value that holds a NUL character, because no environment
variable can hold one.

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
