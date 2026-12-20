# Spec Delta

## ADDED Requirements

### Requirement: The value of a reference
A reference SHALL be replaced by the value that it refers to, in the environment
of the current worktree. References in that value SHALL be replaced first. What
was put in SHALL NOT be searched for references again.

#### Scenario: The address of another app
- **WHEN** `api` has the port 21374 in the environment of a worktree, `web`
  declares `API_URL: http://localhost:${api.PORT}`, and
  `wtctl exec --namespace web printenv API_URL` is run there
- **THEN** `http://localhost:21374` is printed

#### Scenario: A reference to a reference
- **WHEN** `HOST` is `localhost:${PORT}`, `BASE_URL` is `http://${HOST}`, and
  `PORT` is `21374`
- **THEN** the value of `BASE_URL` is `http://localhost:21374`

#### Scenario: The ID of the environment
- **WHEN** a variable holds `shop-${environment.id}` and the environment is
  `k7m2x9qd`
- **THEN** its value is `shop-k7m2x9qd`

#### Scenario: A value that looks like a reference
- **WHEN** `A` holds `$${B}` and `C` holds `${A}`
- **THEN** the value of `C` is `${B}`

### Requirement: No limit to the depth
wtctl SHALL accept references of any depth.

#### Scenario: A long chain
- **WHEN** a config holds 10,000 variables, each of which refers to the next, and
  `wtctl env` is run
- **THEN** the command succeeds

### Requirement: A value that is too long
When a variable with references becomes longer than a system can hand to a
program, which is 131,070 bytes for its name and its value together, a command
that gives the variables to somebody SHALL fail with the error code
`variable_too_long`. The message SHALL name the variable. The limit SHALL be the
same on every system.

#### Scenario: Values that double
- **WHEN** each of 40 variables holds a reference to the next one twice, and
  `wtctl exec` is run
- **THEN** the command fails with the error code `variable_too_long`
- **AND** no program was started
