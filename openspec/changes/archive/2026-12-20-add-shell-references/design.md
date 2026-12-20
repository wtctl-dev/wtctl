# Design

## Context

With `add-references`, `wtctl-config` splits a text into parts, and
`src/orchestrator/` works out the variables in an order in which each comes
after those it refers to. So far a value is always there. wtctl has no warnings:
a command succeeds and says nothing on standard error, or it fails.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Somebody who reads the config sees which values depend on the caller.
- A program never runs with a value that is half there, or with one that was
  meant to be replaced.

**Non-Goals:**

- The same variables in every shell. Asking for a value of the shell means that
  it can differ.

## Decisions

### 1. The prefix

`shell.` says where a value comes from. Without it, a misspelt name could be
found in the shell. No namespace can have this name since `add-references`.

The variables are those that wtctl was started with. Often that is no shell but
an agent or an editor. The word is still the one that people use for it, and
`env.` would be taken for the environment of wtctl.

When somebody writes `${HOME}` and the shell has a `HOME`, the message shows the
form that works. `wtctl-config` does not look at the shell, so it only says which
name is missing, and the CLI adds the advice.

### 2. Without a value

| | The program gets | Why not |
| --- | --- | --- |
| The command fails | nothing, it is not run | Tests that need no key would not run because of one. |
| An empty text | `DATA_DIR=/cache` from `${shell.DATA_ROOT}/cache` | It looks right and is wrong. A script that cleans up could delete another folder. |
| **Not set** | no `DATA_DIR` | The program uses its own default, or says what it misses. |

This differs from a shell, which puts in nothing. The documentation has to say
so.

Working out the variables in order makes this simple. A variable is missing when
one it refers to is missing, and it takes over the reason. So the warning about
`LOG_DIR` names the variable of the shell, and not only `DATA_DIR`.

### 3. Taking a variable away

`exec` gives a program everything the caller has. Assume that the config says
`DATABASE_URL: ${shell.DEV_DB}`, that `DEV_DB` is missing, and that the caller
has a `DATABASE_URL` of the production database. If wtctl only left its own out,
the program would use that one. So `exec` and `shell` remove it. `wtctl-exec`
already does this for programs that it waits for.

`wtctl env` cannot do it. `eval "$(wtctl env)"` leaves the shell's own variable
as it is. Printing `unset` would do more than print variables, and would break
programs that read the output line by line.

### 4. Warnings

The output code of the CLI gains one function that prints warnings. They go to
standard error, so that the output of `env` can still be read by a program. With
`--json`, the warnings of `env` are in the document, because an agent reads that
and may not look at standard error. `exec --json` has no document of its own when
the program runs, so its warnings go to standard error in every case.

In JSON a warning is an object, so that more can be added to it later.

A warning names variables and never holds a value, because values can be
secrets.

### 5. Platforms

The value of a variable can hold any bytes on Linux and macOS, and wtctl works
with text, because JSON does. A value that is not UTF-8 counts as missing, and
the warning says so. Native Windows ignores case in the names of variables, and
its standard library does the same when it is asked for one.

### 6. Tests

- **In `src/orchestrator/`:** a missing variable and those that refer to it, also
  from another namespace, with the variables of the shell given as a list.
- **Through the binary:** `exec` with a `DATABASE_URL` of the caller that must
  not arrive, `env` with standard output and standard error looked at apart,
  `env --json` with a snapshot, and no warning for a namespace that is not used.

## Risks / Trade-offs

- [Inside `wtctl shell`, `${shell.NODE_OPTIONS} --trace-warnings` is worked out
  again and adds the flag twice] → The shell there has the new value already. The
  documentation says so for variables that add to their own.
- [An agent is started without the profile of the user, so a variable is missing
  only there] → The warning names it.
- [A person does not see a warning in the long output of a program] → It comes
  first, and `wtctl env` shows it on its own.
- [`wtctl env` prints a key of the shell] → Who can run it can also print the
  variables of that shell.
