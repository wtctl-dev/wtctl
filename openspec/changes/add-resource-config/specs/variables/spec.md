# Spec Delta

## ADDED Requirements

### Requirement: The value of an output
A reference to an output of a resource SHALL give the output that the resource has in the
environment of the current worktree. `env`, `exec` and `shell` SHALL give it whether or not
the resource is ready, and SHALL NOT contact it.

#### Scenario: Two worktrees
- **WHEN** `DATABASE_NAME` holds `${resource.dev.NAME}`, and two worktrees are attached
- **THEN** `wtctl env` prints another value in each

#### Scenario: The resource was changed in the config
- **WHEN** a setting of a resource is changed in the config, and `wtctl exec` is run before
  the next `attach`
- **THEN** the program gets the outputs of the resource as it is

### Requirement: A resource that the environment does not have
When a variable refers to a resource that the environment does not have, or to an output of
one that cannot be told, `env`, `exec` and `shell` SHALL treat that variable, and any that
refers to it, as they do when a variable of the shell is missing. The warning SHALL name
`wtctl attach`. They SHALL NOT create the resource.

#### Scenario: A resource is added
- **WHEN** a worktree is attached, the resource `dev` and `DATABASE_URL:
  ${resource.dev.URL}` are added to the config in force, and `wtctl exec npm test` is run
- **THEN** `npm test` is run without a `DATABASE_URL`
- **AND** a line on standard error names `DATABASE_URL` and `wtctl attach`

#### Scenario: The key of the vault was lost
- **WHEN** a resource has a password, the server is started without its key, and
  `wtctl env` is run
- **THEN** its output holds no variable that refers to the password or to an address with it

## MODIFIED Requirements

### Requirement: The value of a shell variable
A reference to a variable of the shell SHALL give the value it has when the
command is run. An empty value counts as one. wtctl SHALL NOT send the value to
the server or store it, unless a resource uses it. `attach` SHALL then store it
with the resource, and as a secret value when the setting is a secret one.

#### Scenario: The home folder
- **WHEN** a variable holds `${shell.HOME}/shop-data`, `HOME` is `/home/ada`, and
  `wtctl env` is run
- **THEN** the value is `/home/ada/shop-data`

#### Scenario: Another shell
- **WHEN** a variable holds `${shell.REGION}`, and `wtctl env` is run in two
  shells in which `REGION` differs
- **THEN** each prints the value of its own shell

#### Scenario: Only wtctl knows the shell
- **WHEN** a variable of the config refers to one of the shell and `wtctl exec`
  was run
- **THEN** the value is not in the database

#### Scenario: A resource uses it
- **WHEN** a setting of a resource holds `${shell.DB_HOST}`, the worktree is attached and
  then deleted, and `wtctl cleanup` is run in a shell without `DB_HOST`
- **THEN** the resource is removed from the host on which it was created

#### Scenario: A password from the shell
- **WHEN** a secret setting of a resource holds `${shell.DB_PASSWORD}`, the worktree is
  attached, and the file `wtctl.db` is searched for the password
- **THEN** it is not found

### Requirement: Nothing in place of a missing value
When the config declares a variable that is not set because a value of the
shell or of the vault, or an output of a resource, is missing, `exec` and
`shell` SHALL start the program without a variable of that name, also when they
were started with one.

#### Scenario: The shell has another value
- **WHEN** `DATABASE_URL` holds `${shell.DEV_DB}`, the shell has no `DEV_DB` but
  a `DATABASE_URL` of its own, and a program is run through `wtctl exec`
- **THEN** the program has no `DATABASE_URL`

#### Scenario: The shell has a key that the vault does not have
- **WHEN** `STRIPE_KEY` holds `${vault.STRIPE_KEY}`, nothing is stored, the shell
  has a `STRIPE_KEY`, and a program is run through `wtctl exec`
- **THEN** the program has no `STRIPE_KEY`
