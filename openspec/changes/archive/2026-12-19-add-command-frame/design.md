# Design

## Context

`src/main.rs` starts the Tokio runtime and prints a placeholder. `src/cli/`
is an empty module, and the workspace has no crates yet.

The conventions in `docs/constitution/rust.md` already fix three things this
design builds on:

- Printing happens only in the CLI's output code, and exiting only in `main`.
  Clippy enforces both.
- Errors are typed, and every error that can reach the user maps to an error
  code in `wtctl-model`.
- Integration tests drive the compiled binary, and JSON output is compared
  against saved snapshots.

See `proposal.md` for the motivation, and `specs/cli/spec.md` for the
behaviour.

## Goals / Non-Goals

**Goals:**

- One path that every command's result and every failure passes through, so
  a later command cannot print or exit in its own way.
- Adding an error without giving it a code does not compile.
- Adding a command means writing its arguments, its result type and its
  logic, and nothing about output or exit statuses.

**Non-Goals:**

- A general error type for the crates that do not exist yet. Each crate
  defines its own when it is created.
- Anything the `version` command does not need, such as talking to the
  server.

## Decisions

### 1. The parser reports, and the frame prints and exits

`clap` parses the command line and returns either the parsed command or an
error. It is never allowed to print or to exit. The frame turns its error
into a wtctl error, and the output code prints it.

The flow is:

```
main  -->  cli::run  -->  parse  -->  command  -->  output  -->  exit status
                            |                         ^
                            +--- usage error ---------+
```

`main` creates the runtime, calls the CLI, and returns the status it is
given as its own exit code. It holds no logic.

*Alternative:* let `clap` print and exit on a bad command line, which is its
default. It is rejected because a bad command line could then never be
reported as JSON, and the exit would happen outside `main`.

### 2. Error codes and their statuses live in `wtctl-model`

`wtctl-model` gains an error code type with one value, `usage`. The type
gives each code its text and its exit status, so the two cannot disagree and
both are in one place to read.

This creates the first crate, so the root `Cargo.toml` gains
`members = ["crates/*"]`.

*Alternative:* keep the exit status in the CLI, as a presentation detail. It
is rejected because the mapping from code to status is part of the contract,
and the server will later report failures by the same codes.

### 3. Typed errors with `thiserror`, and no `anyhow`

The CLI has one error type, an enum built with `thiserror`. It starts with
one variant, the usage error. A single function maps each variant to its
error code with an exhaustive match, so a new variant does not compile until
it has a code.

Later crates follow the same pattern: each has its own error enum, and the
CLI's error wraps it.

*Alternative:* `anyhow`. It is rejected because it erases the error's type.
Mapping an error to a code would then mean guessing the type back, and a
failure with no code would compile.

### 4. A command returns a value, and the output code chooses the form

A command returns a result value or an error. The result type knows both of
its forms: it serialises for JSON, and it can write itself as text. The
output code picks one, wraps a JSON result in the document, and writes it.
The document's type is private to the output code, so no command can build
its own.

JSON is written with `serde_json`: compact by default, and with two-space
indentation under `--formatted`.

*Alternative:* each command prints for itself through helper functions. It
is rejected because nothing would stop a command from printing twice or from
skipping the wrapper.

### 5. The output form is chosen before parsing can fail

When the command line is bad there is no parsed command to read `--json`
from. So the frame looks for `--json` and `--formatted` in the raw arguments
first, and stops at the first `--`. That answer decides the form of a usage
error. When parsing succeeds, the parsed flags are used.

*Alternative:* always report a bad command line as text. It is rejected
because an agent that passed `--json` would get nothing it can parse on the
failure it is most likely to cause.

### 6. A usage error takes its wording from the parser

`clap` renders a bad command line as a first paragraph, followed by a tip and
a usage summary. The first paragraph, without its `error: ` prefix and joined
into one line, becomes the message. The rest becomes the hint, which is
printed in human form only. The first line alone is not enough: for a missing
argument, `clap` names the argument on the line after it.

`clap` is built without its colour feature, so what wtctl prints is plain
text in every case.

*Alternative:* write wtctl's own message for each kind of parser error. It
is rejected for now: `clap` already suggests the nearest command and names
the bad argument, and the message wording is not part of the contract.

### 7. What wtctl handles in place of the parser

`clap` has a built-in form of each of these, and each one breaks the
behaviour the spec asks for:

- **`--version`** is a top-level flag of wtctl's own that runs the `version`
  command. The built-in flag prints text and takes no part in `--json`.
- **The `help` command** is wtctl's own. The built-in one reads the `--json`
  in `wtctl help --json` as the name of a command and rejects it.
- **`--formatted` needing `--json`** is checked after parsing. `clap` checks
  its own rule before it joins the flags from either side of the command, so
  it would reject `wtctl --json version --formatted`.
- **A missing command** is checked after parsing, because `--version` takes
  the place of a command. The frame prints the help on standard error in
  human form, and reports a usage error in JSON.

`--help` and `-h` stay with the parser. In every case the parser renders the
text of the help, and the output code prints it.

### 8. Standard output that cannot be written

If writing to standard output fails, for example because the reader closed
the pipe, there is nowhere left to report it. wtctl exits with status 1 and
prints nothing further.

### 9. Dependencies

| Crate | What it is for | Why wtctl does not do it itself |
| --- | --- | --- |
| `clap` | Parsing the command line, and help text | Subcommands, global flags, generated help and suggestions for mistyped commands are a large amount of code that every Rust CLI user already knows the behaviour of. |
| `serde`, `serde_json` | Writing JSON | Correct JSON escaping and number formatting are easy to get wrong, and the config and the protocol will need both crates anyway. |
| `thiserror` | Deriving error types | It removes the hand-written `Display` and conversion code from every error enum, and adds nothing at run time. |
| `snapbox` (tests only) | Running the binary and comparing its output and exit status with snapshots | It does both jobs in one crate, and can rewrite the snapshots when output changes on purpose. |

Each is added to `[workspace.dependencies]` with only the features this
change uses.

### 10. Tests

The integration tests run the compiled binary. They cover these:

- `version` in human form, in JSON, and in formatted JSON.
- An unknown command in human form and in JSON, with the stream and the
  exit status of each.
- `--formatted` without `--json`.
- `wtctl` with no command.
- Help with `--json`, from both the flag and the `help` command.

A snapshot does not hold the version number. The test inserts the package's
version, so a release does not break the snapshots.

Exit status 1 has no reachable case in this change. The first command that
can fail for another reason tests it.

### 11. Platforms

Nothing here is specific to an operating system. Standard output, standard
error and exit statuses behave the same on Linux, macOS and Windows, so
this design depends on no Unix-only facility.

## Risks / Trade-offs

- [The message and hint of a usage error come from how `clap` renders an
  error, so a `clap` upgrade can change them] → The wording is not part of
  the contract, only the code and the status are. The snapshot tests show
  any change when the dependency is raised.
- [Looking for `--json` in the raw arguments could misread an argument that
  is meant for another program] → The search stops at the first `--`. The
  change that adds `wtctl exec`, which passes arguments through, must check
  this rule against its own command line.
- [One schema version covers every command, so a breaking change to one
  command's JSON raises it for all] → A consumer checks one number, and
  wtctl has one thing to track. A version per command can be added later
  without breaking this.
- [The JSON flags are global, so every later command accepts them whether or
  not it has anything to print] → A command with nothing to report still
  prints the wrapper, which tells the caller it succeeded.

## Open Questions

- What `data` holds for a command that has nothing to report. An empty
  object is the likely answer. The first such command decides.
