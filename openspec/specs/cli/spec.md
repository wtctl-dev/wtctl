# cli Specification

## Purpose

What every wtctl command shares: how a command line is accepted or rejected,
the human and JSON output forms, the schema version, error codes and exit
statuses. It also holds the commands that are about wtctl itself. The
behaviour of any other command belongs to that command's own capability.

## Requirements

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

### Requirement: JSON output is wrapped
Every JSON document SHALL be an object that holds `schema_version` and
exactly one of `data` and `error`. On success it SHALL hold `data`, an object
with the command's result. On failure it SHALL hold `error`. Every key wtctl
writes SHALL be in lower case, with words joined by underscores, except inside
of a JSON Schema, whose keys are those of that standard.

#### Scenario: A command succeeds
- **WHEN** a command succeeds with `--json`
- **THEN** the document holds `schema_version` and `data`, and no `error`

#### Scenario: A command fails
- **WHEN** a command fails with `--json`
- **THEN** the document holds `schema_version` and `error`, and no `data`

#### Scenario: A JSON Schema in the output
- **WHEN** `wtctl schema --json` is run
- **THEN** `data.schema` holds the key `additionalProperties`

### Requirement: Schema version
`schema_version` SHALL be an integer that is the same for every command of
one wtctl binary. It SHALL be raised when a release removes or renames a
field in any command's JSON, or changes a field's type or meaning. Adding a
field SHALL NOT raise it. The first schema version is 1.

#### Scenario: Any command prints JSON
- **WHEN** any command is run with `--json`
- **THEN** `schema_version` in the document is `1`

### Requirement: Formatted JSON
With `--json`, wtctl SHALL accept a `--formatted` flag that prints the
document indented over several lines. The document SHALL hold the same value
with and without `--formatted`. `--formatted` without `--json` SHALL be
rejected as a command line wtctl cannot accept.

#### Scenario: Both flags are given
- **WHEN** `wtctl version --json --formatted` is run
- **THEN** the document is indented over several lines
- **AND** it parses to the same value as the output of `wtctl version --json`

#### Scenario: `--formatted` is given alone
- **WHEN** `wtctl version --formatted` is run
- **THEN** the command fails with the error code `usage`

### Requirement: A failure carries an error code
Every failure SHALL carry an error code and a message. The code names the
kind of failure in lower-case words joined by underscores, and is part of the
contract. The message is written for a person, and its wording MAY change in
any release. In JSON, `error` SHALL be an object that holds both as the
strings `code` and `message`.

#### Scenario: A command fails with `--json`
- **WHEN** a command fails and `--json` was given
- **THEN** `error.code` in the document is the error code
- **AND** `error.message` is a sentence that describes the failure

### Requirement: A failure in human form
Without `--json`, a failure SHALL be printed on standard error. Its first
line SHALL be `error[<code>]: <message>`. Nothing SHALL be printed on
standard output.

#### Scenario: A command fails without `--json`
- **WHEN** a command fails with the error code `usage` and `--json` was not
  given
- **THEN** the first line on standard error starts with `error[usage]: `
- **AND** nothing is printed on standard output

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

### Requirement: A command line wtctl cannot accept
An unknown command, an unknown flag, and a missing or invalid argument SHALL
fail with the error code `usage`, before anything else is done. In human
form, the error SHALL be followed by a hint that says how to get help. The
failure SHALL be in JSON form when `--json` appears on the command line
before any `--` argument.

#### Scenario: An unknown command
- **WHEN** `wtctl atach` is run
- **THEN** the first line on standard error starts with `error[usage]: `
- **AND** a hint that says how to get help follows it
- **AND** wtctl exits with status 2

#### Scenario: An unknown command with `--json`
- **WHEN** `wtctl atach --json` is run
- **THEN** standard output holds one JSON document whose `error.code` is
  `usage`
- **AND** wtctl exits with status 2

#### Scenario: An unknown flag
- **WHEN** `wtctl version --nope` is run
- **THEN** the command fails with the error code `usage`

### Requirement: No command given
Running `wtctl` with no command SHALL fail with the error code `usage`. In
human form, wtctl SHALL print its help on standard error in place of the
error line.

#### Scenario: No command, in human form
- **WHEN** `wtctl` is run with no arguments
- **THEN** the help is printed on standard error
- **AND** wtctl exits with status 2

#### Scenario: No command, with `--json`
- **WHEN** `wtctl --json` is run
- **THEN** standard output holds one JSON document whose `error.code` is
  `usage`
- **AND** wtctl exits with status 2

### Requirement: Help
`--help` and `-h`, on wtctl or on any command, and the `help` command SHALL
print help as text on standard output and exit with status 0. Help SHALL be
text even when `--json` is given.

#### Scenario: Help for wtctl
- **WHEN** `wtctl --help` is run
- **THEN** the help, which lists the commands, is printed on standard output
- **AND** wtctl exits with status 0

#### Scenario: Help with `--json`
- **WHEN** `wtctl --help --json` is run
- **THEN** the output is the same as for `wtctl --help`

### Requirement: The version command
`wtctl version` SHALL report the version of the wtctl binary. In human form
it SHALL print `wtctl <version>`. In JSON, `data` SHALL hold the version as
the string `version`. The flags `--version` and `-V` SHALL behave as the
`version` command, including with `--json`.

#### Scenario: Version in human form
- **WHEN** `wtctl version` is run with wtctl at version 0.1.0
- **THEN** standard output is `wtctl 0.1.0`

#### Scenario: Version in JSON
- **WHEN** `wtctl version --json` is run with wtctl at version 0.1.0
- **THEN** standard output is
  `{"schema_version":1,"data":{"version":"0.1.0"}}`

#### Scenario: The version flag
- **WHEN** `wtctl --version --json` is run
- **THEN** the output is the same as for `wtctl version --json`

### Requirement: The worktree a command works on
A command that works on a worktree SHALL work on the one that contains the
current folder, whichever of its folders that is. Outside a git worktree,
which includes a bare repository and the inside of a `.git` folder, it SHALL
fail with the error code `not_in_worktree`.

#### Scenario: A folder inside a worktree
- **WHEN** such a command is run in a folder below the root of a worktree
- **THEN** it does the same as at the root of that worktree

#### Scenario: Outside a repository
- **WHEN** such a command is run in a folder that is in no git repository
- **THEN** it fails with the error code `not_in_worktree`

#### Scenario: A bare repository
- **WHEN** such a command is run in the folder of a bare repository
- **THEN** it fails with the error code `not_in_worktree`

### Requirement: A failure of git
When a command needs git, and git is not installed or fails in a way the
command does not expect, the command SHALL fail with the error code
`git_failed`. The message SHALL say that git is missing, or hold what git
printed.

#### Scenario: Git is not installed
- **WHEN** a command that works on a worktree is run and there is no `git`
  on the `PATH`
- **THEN** it fails with the error code `git_failed`
- **AND** the message says that git was not found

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

### Requirement: Worktrees that change meanwhile
A command SHALL NOT fail because another worktree of the repository is added or removed at the same moment, whether by wtctl or by
another tool. When git cannot read what it keeps about a worktree, or cannot add an entry of its own because of this, wtctl SHALL
run the same git command again, for up to a second. When git still cannot, the command SHALL fail with the error code `git_failed`
and hold what git printed. Any other failure of git SHALL be reported without another try.

#### Scenario: A worktree is being added
- **WHEN** `wtctl lease fix-search` is run while git cannot read the entry of another worktree, and the entry is gone or complete a moment
  later
- **THEN** the command succeeds

#### Scenario: An entry that stays broken
- **WHEN** git cannot read the entry of a worktree, this does not change, and `wtctl lease fix-search` is run
- **THEN** the command fails with the error code `git_failed`, and the message names the file that git could not read
