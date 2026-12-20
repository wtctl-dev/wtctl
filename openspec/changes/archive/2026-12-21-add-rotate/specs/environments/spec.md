# Spec Delta

## ADDED Requirements

### Requirement: Values left behind in status
`wtctl status` without `--all` SHALL name the generated values that the
environment has and the config in force does not ask for, and the command that
removes each. In JSON, `data` SHALL also hold `leftovers`, a list of objects
with the strings `namespace` and `name`. It SHALL be `null` when the config
cannot be used, and the command SHALL then succeed all the same.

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
