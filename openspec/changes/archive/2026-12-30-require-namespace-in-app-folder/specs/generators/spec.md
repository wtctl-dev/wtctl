# generators Specification Delta

## MODIFIED Requirements

### Requirement: The rotate command
`wtctl rotate` SHALL throw away every generated value that the current
worktree's environment has for the root namespace, those of its resources
included, and SHALL make a new one for each that the config in force or a
resource asks for there. It SHALL NOT ask for confirmation. It SHALL replace
all of them or none.

#### Scenario: The root namespace
- **WHEN** an environment has a port for `root.PORT` and one for `web.PORT`, a
  program listens on each, and `wtctl rotate` is run at the root of the worktree
- **THEN** `root.PORT` has another port than before
- **AND** `web.PORT` is the same as before

#### Scenario: A variable that is no longer in the config
- **WHEN** an environment has a value for `root.OLD_PORT`, the config no longer
  has that variable, and `wtctl rotate` is run
- **THEN** the environment has no value for `root.OLD_PORT`

#### Scenario: Another worktree
- **WHEN** two worktrees are attached and `wtctl rotate --all` is run in one
- **THEN** the values of the other are the same as before

#### Scenario: The password of a resource
- **WHEN** the root namespace has a resource with a password that wtctl made, and
  `wtctl rotate` is run
- **THEN** the password is another one than before

### Requirement: Rotating a part
`wtctl rotate --namespace <name>` SHALL do this for the values of another
namespace, those of its resources included. `wtctl rotate <variable>` SHALL do
it for one variable of the root namespace, and with `--namespace <name>` for one
of that namespace. None of them SHALL touch another value.

#### Scenario: One port
- **WHEN** a program listens on the port of `web.PORT`, and
  `wtctl rotate PORT --namespace web` is run in any folder of the worktree
- **THEN** `web.PORT` has another port than before
- **AND** every other value is the same as before

#### Scenario: One port of the root namespace
- **WHEN** a program listens on the port of `root.PORT`, and `wtctl rotate PORT`
  is run at the root of the worktree
- **THEN** `root.PORT` has another port than before
- **AND** every other value is the same as before

#### Scenario: One namespace
- **WHEN** a program listens on each port of `api` and `web`, and
  `wtctl rotate --namespace web` is run in the folder of `api`
- **THEN** every port of `web` is another one than before
- **AND** every port of `api` is the same as before

#### Scenario: One that is left behind
- **WHEN** an environment has a value for `web.OLD_PORT`, the config no longer
  has that variable, and `wtctl rotate OLD_PORT --namespace web` is run
- **THEN** that value is removed, and every other one is the same as before

## ADDED Requirements

### Requirement: Rotate in the folder of an app
When the config in force has a root namespace, and `wtctl rotate` is run without `--namespace` and `--all` in the folder of another
namespace or below it, the command SHALL fail with the error code `namespace_required`, as `env` does there. Every value SHALL stay as it
is.

#### Scenario: Without a flag
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl rotate` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`
- **AND** every value is the same as before

#### Scenario: One variable
- **WHEN** both namespaces have a generated `PORT`, and `wtctl rotate PORT` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`
- **AND** both ports are the same as before

#### Scenario: Every namespace
- **WHEN** `wtctl rotate --all` is run in `apps/web`
- **THEN** the values of both namespaces are replaced
