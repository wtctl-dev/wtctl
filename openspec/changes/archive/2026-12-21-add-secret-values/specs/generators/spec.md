# Spec Delta

## ADDED Requirements

### Requirement: A secret text
The generator `text` with `secret: true` SHALL make a text as it does without it,
and the server SHALL keep it as a secret value of the vault. `env`, `exec` and
`shell` SHALL give it to a program or a person as they do any other. It SHALL be
removed with its environment.

#### Scenario: A program gets it
- **WHEN** `SESSION_KEY` holds `{ generate: text, secret: true }` and
  `wtctl exec printenv SESSION_KEY` is run twice
- **THEN** both print the same text of 32 characters

#### Scenario: In another variable
- **WHEN** `COOKIE` holds `v1:${SESSION_KEY}` and `wtctl env` is run
- **THEN** the value of `COOKIE` is `v1:` and the value of `SESSION_KEY`

#### Scenario: The worktree is detached
- **WHEN** a worktree with a secret text is detached
- **THEN** the database holds nothing of that value

#### Scenario: Left behind
- **WHEN** a variable with a secret text is taken out of the config and
  `wtctl status` is run
- **THEN** its name is among the values that are left behind

### Requirement: Marking a text as secret
Adding `secret: true` to a text, or taking it away, SHALL count as another option,
so that the value is replaced. `secret: false` SHALL mean the same as no `secret`.

#### Scenario: A text becomes secret
- **WHEN** an environment has a text, `secret: true` is added to the variable, and
  `wtctl env` is run
- **THEN** the value is another text

#### Scenario: Nothing changes
- **WHEN** an environment has a text, `secret: false` is added to the variable,
  and `wtctl env` is run
- **THEN** the value is the same as before

## MODIFIED Requirements

### Requirement: A generated value
Each environment SHALL have a value of its own for every variable that the
config gives a generator. Once made, the value SHALL stay the same until it is
rotated, its generator is changed or the environment is removed, also when the
server is started again, the worktree is moved, or it changes branch. A secret
value that cannot be decrypted SHALL count as one that the environment does not
have.

#### Scenario: Two worktrees
- **WHEN** the config holds `PORT: { generate: port }` and two worktrees are
  attached
- **THEN** `wtctl exec printenv PORT` prints a different number in each

#### Scenario: The server is started again
- **WHEN** an environment has a port and the server is stopped and started
- **THEN** `wtctl exec printenv PORT` prints the same number as before

#### Scenario: The same name in two namespaces
- **WHEN** the namespaces `api` and `web` each declare
  `PORT: { generate: port }`
- **THEN** the two have different ports in one environment

#### Scenario: The key was lost
- **WHEN** an environment has a secret text and a port, the server is started
  without the key, and `wtctl env` is run twice
- **THEN** both print the same new text
- **AND** the port is the same as before
