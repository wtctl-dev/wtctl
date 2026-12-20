# Spec Delta

## MODIFIED Requirements

### Requirement: Human output by default
Without `--json`, a command SHALL print its result as text on standard
output. A command that succeeds SHALL print nothing on standard error. The
server running in the foreground is an exception: it writes its log on
standard error. So is a command that runs a program, whose output is that of
the program.

#### Scenario: A command succeeds without `--json`
- **WHEN** a command other than the foreground server succeeds and `--json`
  was not given
- **THEN** its result is printed as text on standard output
- **AND** nothing is printed on standard error

#### Scenario: The foreground server writes its log
- **WHEN** `wtctl server` is run without `--json`
- **THEN** its log is written on standard error
- **AND** nothing is printed on standard output

### Requirement: JSON output on request
wtctl SHALL accept a `--json` flag before or after the command name. With it,
a command SHALL print exactly one JSON document on standard output, followed
by a newline, whether it succeeds or fails. Without `--formatted`, the
document SHALL be on a single line. Standard error is not part of the
contract and MAY carry other text. Help is an exception, and is always text.
So is a program that a command has started, whose output wtctl does not touch.

#### Scenario: The flag comes after the command
- **WHEN** `wtctl version --json` is run
- **THEN** standard output holds exactly one JSON document, on one line

#### Scenario: The flag comes before the command
- **WHEN** `wtctl --json version` is run
- **THEN** the output is the same as for `wtctl version --json`

#### Scenario: A command fails with `--json`
- **WHEN** a command fails and `--json` was given
- **THEN** standard output holds exactly one JSON document, which describes
  the failure

#### Scenario: A program is run with `--json`
- **WHEN** `wtctl --json exec echo hello` is run in an attached worktree
- **THEN** standard output is `hello`

#### Scenario: A program is not run, with `--json`
- **WHEN** `wtctl --json exec echo hello` is run in a worktree that is not
  attached
- **THEN** standard output holds one JSON document whose `error.code` is
  `not_attached`

### Requirement: Exit status
wtctl SHALL exit with status 0 when a command succeeds, 2 when it cannot
accept the command line, and 1 for any other failure. Each error code SHALL
map to exactly one exit status. The status SHALL be the same with and without
`--json`. Once a command has started a program in its place, the exit status is
that of the program.

#### Scenario: A command succeeds
- **WHEN** a command succeeds
- **THEN** wtctl exits with status 0

#### Scenario: The command line cannot be accepted
- **WHEN** wtctl cannot accept the command line
- **THEN** wtctl exits with status 2

#### Scenario: A command fails for another reason
- **WHEN** a command fails for a reason other than its command line
- **THEN** wtctl exits with status 1

#### Scenario: A program fails
- **WHEN** `wtctl exec sh -c 'exit 3'` is run in an attached worktree
- **THEN** the caller sees the exit status 3
