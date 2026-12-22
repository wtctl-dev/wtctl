# Spec Delta

## MODIFIED Requirements

### Requirement: The value of a shell variable
A reference to a variable of the shell SHALL give the value it has when the
command is run. An empty value counts as one. wtctl SHALL NOT send the value to
the server or store it, unless a resource uses it or it is written into an env
file. `attach` SHALL store what a resource uses with the resource, and as a secret
value when the setting is a secret one. An env file SHALL hold the value of the
shell in which it was written.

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

#### Scenario: An env file
- **WHEN** the root namespace has `env_files: [.env]` and a variable that holds `${shell.REGION}`, and
  `wtctl attach` is run in a shell in which `REGION` is `eu`
- **THEN** `.env` has `eu`, and the value is not in the database
