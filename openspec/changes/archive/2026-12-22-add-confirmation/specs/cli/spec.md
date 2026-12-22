# Spec Delta

## ADDED Requirements

### Requirement: Asking before something is destroyed
A command that destroys an environment SHALL list what it will remove and ask on the terminal
whether to go on. Only `y` and `yes`, in upper or lower case, SHALL count as a yes. After any
other answer, the command SHALL change nothing and fail with the error code `not_confirmed`.
The question SHALL NOT be on standard output. What was typed before the question SHALL NOT count
as an answer.

#### Scenario: The answer is yes
- **WHEN** `wtctl detach` asks on a terminal, and `y` is typed
- **THEN** the environment is removed

#### Scenario: Only the return key
- **WHEN** `wtctl detach` asks on a terminal, and only the return key is pressed
- **THEN** the command fails with the error code `not_confirmed`, and nothing is changed

#### Scenario: Typed too early
- **WHEN** `y` and the return key are typed before `wtctl detach` asks
- **THEN** the command still waits for an answer to its question

#### Scenario: JSON
- **WHEN** `wtctl detach --json` is run on a terminal, and `y` is typed
- **THEN** standard output holds one JSON document and nothing of the question

### Requirement: Answering in advance
Such a command SHALL accept `--yes`, and `-y` for the same, and SHALL then not ask. The flag
SHALL be spelled the same on every command that asks, and SHALL be needed in every worktree
alike.

#### Scenario: With the flag
- **WHEN** `wtctl detach --yes` is run without a terminal
- **THEN** the environment is removed, and nothing is asked

### Requirement: Nobody to ask
When such a command has something to ask and standard input or standard error is not a terminal,
it SHALL change nothing and fail with the error code `no_terminal`. The message SHALL list what would be
removed, and SHALL name `--yes`.

#### Scenario: An agent runs it
- **WHEN** an agent runs `wtctl detach` in an attached worktree without a terminal
- **THEN** the command fails with the error code `no_terminal`
- **AND** the message names `--yes`, and the worktree is attached as before

#### Scenario: Nobody would see the question
- **WHEN** `wtctl detach` is run on a terminal with standard error in a file
- **THEN** the command fails with the error code `no_terminal`, and nothing is changed
