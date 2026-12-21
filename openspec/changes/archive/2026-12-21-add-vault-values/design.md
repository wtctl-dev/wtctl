# Design

## Context

`add-secret-values` gives the server a vault that encrypts a value and decrypts
it, and lets the registry store the bytes. References to the shell already have
the rules for a value that is not there: the variable is not set, and there is a
warning. The server keeps everything by environment so far, and knows a project
only as an ID on each environment.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A developer does one thing once for each key, and every worktree works.
- Whoever reads the config sees which values a project needs.
- An agent that misses a key says what the developer has to run.

**Non-Goals:**

- Keeping a stored value from a process of the same user.

## Decisions

### 1. A reference, and not a variable by itself

```yaml
STRIPE_KEY: ${vault.STRIPE_KEY}
CALLBACK: https://user:${vault.TOKEN}@example.com
```

The form is that of `${shell.NAME}`, and the name of the variable and that of the
value can differ.

*Alternative:* every value of the vault becomes a variable of every app. That
needs no line in the config, but nobody could tell from the config what a new
clone needs, and each app of a monorepo would get every secret.

### 2. By project

The values belong to the ID of the project in the config in force. A monorepo
stores a key once. If two apps need different ones, they refer to two names.

The values are there before the first environment, and stay after the last one.
So they are in a table of their own, `vault_value`, with the project and the name
as its key and the encrypted bytes. A module of the registry owns the table.

### 3. Reading a value

The value is never on the command line, because it would then be in the history of
the shell and in the list of processes. When it is there by mistake, the error does
not quote it, because the output of a command is often kept too.

| Standard input | What `set NAME` does |
| --- | --- |
| a terminal | asks, and shows nothing of what is typed |
| anything else | reads to the end, without the last line break |

An empty value is refused. In `./new-key.sh | wtctl vault set KEY`, a script that
fails gives nothing, and would otherwise overwrite a good key with nothing.

The limit of 65,536 bytes is far above any key. It keeps the answer to a request
below the limit of a message, 1 MiB, for a dozen of the longest values.

### 4. The terminal

`wtctl-platform` reads the value. It opens the terminal itself, `/dev/tty`, to
ask, so that standard output and standard error hold nothing but the result and
warnings.

It turns off two things for as long as it asks: showing what is typed, and waiting
for whole lines. In a mode with whole lines, macOS cuts a line at 1,024 bytes and
Linux at 4,096, and a long token would be cut without a word. Ctrl-Z does nothing,
because a suspended command would leave the terminal to the shell as it is.

Ctrl-C stays a signal, so it also works while a value is being stored. The command
catches the signals that end a program, puts the terminal back, and then ends with
the same signal. `Drop` puts the terminal back in every other case. Ending with a
signal that was caught takes `unsafe`, which wtctl does not have, so the crate
`signal-hook` does it. Its core, `signal-hook-registry`, already comes with Tokio.

The keys that a terminal handles itself in a mode with whole lines, such as
backspace, Ctrl-U and Ctrl-W, are then up to wtctl, which takes them from the
settings of the terminal. Nobody sees what is typed, so nobody would notice that
another key, such as an arrow, has become part of the value. A value with a control
character is refused, and has to come from standard input.

So is a pasted text of several lines, because the first line alone would overwrite a
good value with a wrong one. After the end of a line, the command waits a tenth of a
second for more. What is still to be read is thrown away before each question and at
the end, so that it does not answer the next question and is not run by the shell.

*Alternative:* the crate `rpassword`. It reads a whole line, so a long token would
be cut there too. `rustix`, which wtctl has, offers what is needed.

### 5. All that is missing at once

`wtctl vault set` without a name is for a new clone. It stores each value as soon
as it is typed, so that an interrupted command keeps what it has. An empty answer
skips the value, because nobody has every key at hand.

Without a terminal there is nobody to ask, and one input cannot be split into
several values. The command fails and lists the names, so an agent can pass them
on to the developer.

### 6. A value that is not there

`src/orchestrator/` already takes over the reason from one variable to those that
refer to it. The reason gains two kinds: the vault has no such value, and the
vault cannot decrypt it. Both messages name `wtctl vault set <name>`.

`env`, `exec` and `shell` ask the server only for the values that the namespace
needs, and send no request when it needs none.

### 7. Attach

`attach` asks for the names that the config refers to in every namespace before
it makes anything. If that request fails, nothing is left behind. The warnings
come with the result, with `--json` in the document, as in `env`.

It does not ask for the values. It is mostly run by an agent or a setup hook, and
a command that sometimes asks is hard to use in a script.

### 8. The requests

| Request | Answer |
| --- | --- |
| store a value of a project | nothing |
| remove a value of a project | whether there was one |
| read values of a project by name | those that are there, each with its value or that it cannot be decrypted |
| list the values of a project | each name, and whether it can be decrypted |

Each is one change or one read, and is safe to send again. `remove` says that
there was none when only the answer to the first attempt was lost, as `cleanup`
already has to deal with. The value has the type that prints nothing of itself.

### 9. Platforms

The terminal is the only part that differs between systems, and it is in
`wtctl-platform`. `rustix` has the calls for Linux and macOS. Native Windows has
other calls for the same settings, and `CONIN$` and `CONOUT$` in place of
`/dev/tty`.

### 10. Tests

- **In `wtctl-config`:** the tables of texts and configs grow by the reference.
- **In `src/orchestrator/`:** a missing and an unreadable value, and a variable
  that refers to one of them.
- **In `wtctl-registry`:** two projects, overwriting, removing, and a changed key.
- **Through the binary:** `set` from standard input with each value that is
  refused, `list` and `remove` with snapshots, `set` without a terminal, two
  worktrees that get one value, and the warnings of `attach`.
- **The terminal:** tests with a pseudo-terminal, for a typed value, one that is
  refused, Ctrl-C and another signal, which look at the settings afterwards.

## Risks / Trade-offs

- [The ID of a project is in its config, and anybody can copy it into a config of
  their own. A command of wtctl in that repository then uses the values of the
  other project] → Whoever runs the code of a strange repository gives it their
  rights anyway, and it could run `wtctl env` itself. The documentation says so.
- [A misspelt name is stored without a word] → The right one is still missing, so
  the warning stays, and `list` shows the wrong one as not used.
- [Values of a project that nobody uses any more stay] → They are encrypted, and
  `remove` works in any clone. A list across projects can come later.
- [Two namespaces show the same warning in `attach`] → `attach` warns once for
  each value, and not for each variable.
