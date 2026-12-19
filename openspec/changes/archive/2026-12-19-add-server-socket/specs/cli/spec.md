# Spec Delta

## MODIFIED Requirements

### Requirement: Human output by default
Without `--json`, a command SHALL print its result as text on standard
output. A command that succeeds SHALL print nothing on standard error. The
server running in the foreground is the one exception: it writes its log on
standard error.

#### Scenario: A command succeeds without `--json`
- **WHEN** a command other than the foreground server succeeds and `--json`
  was not given
- **THEN** its result is printed as text on standard output
- **AND** nothing is printed on standard error

#### Scenario: The foreground server writes its log
- **WHEN** `wtctl server` is run without `--json`
- **THEN** its log is written on standard error
- **AND** nothing is printed on standard output
