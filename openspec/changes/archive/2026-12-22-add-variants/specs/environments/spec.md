# Spec Delta

## MODIFIED Requirements

### Requirement: Ports in status
`wtctl status` without `--all` SHALL show the ports that the environment of the
worktree has, also those that the config no longer asks for. It SHALL NOT make
any. In JSON, `data` SHALL also hold `ports`, a list of objects with the string
`namespace`, `variant`, a string or `null` for a default value, the string
`name`, the name of the variable, and the number `port`, sorted by the first
three. It is empty when the worktree is not attached.

#### Scenario: An environment with a port
- **WHEN** the variable `PORT` of `web` has the port 21374 and
  `wtctl status --json` is run
- **THEN** `data.ports` is `[{"namespace":"web","variant":null,"name":"PORT","port":21374}]`

#### Scenario: The human form
- **WHEN** the same environment is reported without `--json`
- **THEN** the output names `web.PORT` and `21374`

#### Scenario: A branch without a config
- **WHEN** `wtctl status` is run in an attached worktree for which there is no
  config
- **THEN** the command succeeds and shows the ports

#### Scenario: A worktree that is not attached
- **WHEN** `wtctl status --json` is run in a worktree that is not attached
- **THEN** `data.ports` is an empty list

#### Scenario: The port of a variant
- **WHEN** the variant `test` of `web` has the port 21375 for `PORT`, and `wtctl status` is run
- **THEN** the output names `web.test.PORT` and `21375`

### Requirement: Values left behind in status
`wtctl status` without `--all` SHALL name the generated values that the
environment has and the config in force does not ask for, and the command that
removes each. In JSON, `data` SHALL also hold `leftovers`, a list of objects
with the strings `namespace` and `name`, and with `variant`, a string or `null`.
It SHALL be `null` when the config cannot be used, and the command SHALL then
succeed all the same.

#### Scenario: A variable was taken out
- **WHEN** an environment has a port for `web.OLD_PORT`, the config no longer has
  that variable, and `wtctl status` is run
- **THEN** the output names `wtctl rotate OLD_PORT --namespace web`

#### Scenario: Nothing is left behind
- **WHEN** the config asks for every value that the environment has, and
  `wtctl status --json` is run
- **THEN** `data.leftovers` is an empty list

#### Scenario: The config cannot be used
- **WHEN** the config in force breaks a rule and `wtctl status --json` is run in
  an attached worktree
- **THEN** the command succeeds and `data.leftovers` is `null`

#### Scenario: A variant no longer has its own port
- **WHEN** an environment has a port for `web.PORT` and one for `web.test.PORT`, the config asks only for the first,
  and `wtctl status` is run
- **THEN** the output names `web.test.PORT` and `wtctl rotate PORT --namespace web`
- **AND** it says that this command also replaces `web.PORT`
