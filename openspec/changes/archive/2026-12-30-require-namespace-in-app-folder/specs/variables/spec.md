# variables Specification Delta

## MODIFIED Requirements

### Requirement: The root namespace
The root namespace SHALL be the one whose folder is `.`, whatever its name is. A command that works on a namespace SHALL take the root
namespace, except where the flag `--namespace` is needed. The current folder SHALL never make it take another one.

#### Scenario: In the folder of another namespace
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl env` is run in `apps/web/src`
- **THEN** it prints no variable, and fails with the error code `namespace_required`

#### Scenario: In a folder that belongs to no other namespace
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl env` is run in `apps/web-admin`
- **THEN** it prints the variables of `root`

#### Scenario: Another name
- **WHEN** the namespace with the folder `.` is called `shop`, and `wtctl env` is run
- **THEN** it prints the variables of `shop`

### Requirement: Naming a variant
`env`, `exec` and `shell` SHALL accept `--variant <name>`, and SHALL then take that variant of the namespace that they
work on. Without the flag, they SHALL take the default values, also in a shell that `wtctl shell --variant` has opened.
In JSON, `data` of `env` SHALL hold `variant`, the name of the variant, or `null` without one.

#### Scenario: Running the tests
- **WHEN** `web` declares `LOG_LEVEL: debug` and its variant `test` declares `LOG_LEVEL: warn`, and
  `wtctl exec --namespace web --variant test printenv LOG_LEVEL` is run
- **THEN** `warn` is printed

#### Scenario: Without the flag
- **WHEN** the same is run without `--variant`
- **THEN** `debug` is printed

#### Scenario: The root namespace
- **WHEN** the root namespace has a variant `test`, and `wtctl env --variant test` is run in a folder that belongs to no other namespace
- **THEN** it prints the variables of that variant

## ADDED Requirements

### Requirement: The flag in the folder of an app
When the config in force has a root namespace, and a command that works on a namespace is run without `--namespace` in the folder of
another namespace or below it, the command SHALL fail with the error code `namespace_required`. It SHALL run no program, and SHALL not
start a suspended environment. The message SHALL name the namespace of the folder and the root namespace, each with the flag that takes
it. When the folders of several namespaces hold the current one, the deepest SHALL count.

#### Scenario: A program in the folder of an app
- **WHEN** `root` has the folder `.` and `web` has `apps/web`, and `wtctl exec npm run migrate` is run in `apps/web/src`
- **THEN** the command fails with the error code `namespace_required`, and `npm` is not run
- **AND** the message names `--namespace web` and `--namespace root`

#### Scenario: The root namespace is meant
- **WHEN** `wtctl env --namespace root` is run in `apps/web`
- **THEN** it prints the variables of `root`

#### Scenario: One app inside another
- **WHEN** `web` has `apps/web` and `api` has `apps/web/api`, and `wtctl env` is run in `apps/web/api`
- **THEN** the message names `--namespace api`, and not `--namespace web`

#### Scenario: A variant that only the root namespace has
- **WHEN** the root namespace has a variant `test`, and `wtctl exec --variant test npm test` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`

#### Scenario: A step of a hook
- **WHEN** a step of `web` in `apps/web` runs `wtctl exec --variant test npm run migrate`, and `wtctl attach` runs the step
- **THEN** that command fails with the error code `namespace_required`

#### Scenario: A suspended environment
- **WHEN** the environment is suspended, and `wtctl exec npm test` is run in `apps/web`
- **THEN** the command fails with the error code `namespace_required`, and the environment is still suspended
