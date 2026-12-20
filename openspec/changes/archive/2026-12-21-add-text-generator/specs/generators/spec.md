# Spec Delta

## ADDED Requirements

### Requirement: Random text
The generator `text` SHALL give a text of lower-case letters and digits, each of
which is as likely as any other, from a source of random bytes that is fit for
keys. It SHALL have the number of characters that `length` says, and 32 without
it.

#### Scenario: Without a length
- **WHEN** a variable holds `{ generate: text }`
- **THEN** its value is 32 characters long and holds only lower-case letters and
  digits

#### Scenario: With a length
- **WHEN** a variable holds `{ generate: text, length: 8 }`
- **THEN** its value is 8 characters long

#### Scenario: Two worktrees with a text
- **WHEN** two worktrees are attached and the config asks for a text
- **THEN** each has another text, and keeps it

## MODIFIED Requirements

### Requirement: A generator that was changed
When the config gives a variable another generator than the one its value was
made with, the commands that make missing values SHALL replace the value. Another
kind and another option SHALL both count. wtctl SHALL NOT change anything for a
program that is running.

#### Scenario: The range is changed
- **WHEN** an environment has a port from the common range, the variable is given
  `range: web`, and `wtctl exec` runs a program
- **THEN** the program has a port from 20000 to 23999
- **AND** the old port is free for other environments

#### Scenario: Another part of the config is changed
- **WHEN** any other setting or variable is changed in the config
- **THEN** the port is the same as before

#### Scenario: A program is running
- **WHEN** a shell was started with `wtctl shell`, and the generator of `PORT` is
  changed
- **THEN** `PORT` in that shell is the same as before
- **AND** a shell that is started afterwards has the new value

#### Scenario: Another kind
- **WHEN** an environment has a port for `ID`, the variable is changed to
  `{ generate: text }`, and `wtctl env` is run
- **THEN** the value of `ID` is a text of 32 characters
- **AND** the port is free for other environments

#### Scenario: Another length
- **WHEN** an environment has a text of 32 characters, `length: 64` is added to
  the variable, and `wtctl env` is run
- **THEN** the value is another text, of 64 characters
