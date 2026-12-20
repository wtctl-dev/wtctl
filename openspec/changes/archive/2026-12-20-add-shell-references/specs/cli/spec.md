# Spec Delta

## ADDED Requirements

### Requirement: Warnings
A warning SHALL be printed on standard error, on a line of its own that starts
with `warning: `, with a control character written as an escape. It SHALL NOT
change the exit status. A command that runs a program SHALL print its warnings
before the program starts. With `--json`, a warning that is in the document SHALL
NOT also be printed.

#### Scenario: A command succeeds with a warning
- **WHEN** `wtctl env` succeeds and has something to warn about
- **THEN** standard output holds only the variables
- **AND** standard error holds a line that starts with `warning: `
- **AND** the exit status is 0

#### Scenario: JSON
- **WHEN** `wtctl env --json` succeeds and has something to warn about
- **THEN** standard output holds one JSON document with the warning in it
- **AND** nothing is printed on standard error

## MODIFIED Requirements

### Requirement: Human output by default
Without `--json`, a command SHALL print its result as text on standard
output. A command that succeeds SHALL print nothing but warnings on standard
error. The server running in the foreground is an exception: it writes its log
on standard error. So is a command that runs a program, whose output is that of
the program.

#### Scenario: A command succeeds without `--json`
- **WHEN** a command other than the foreground server succeeds without a
  warning, and `--json` was not given
- **THEN** its result is printed as text on standard output
- **AND** nothing is printed on standard error

#### Scenario: The foreground server writes its log
- **WHEN** `wtctl server` is run without `--json`
- **THEN** its log is written on standard error
- **AND** nothing is printed on standard output
