# Design

## Context

With `add-ports`, the value of a variable is a text or a generator, and
`src/orchestrator/` goes from a config and the generated values to the variables
of a namespace. The CLI has the values of all namespaces, because it asks the
server for all of them.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A mistake in a reference is found before anything runs, and the message points
  at the place in the config.
- The same config gives the same variables whoever runs a command.
- Nothing in wtctl depends on how deep references go.

**Non-Goals:**

- A language. A reference puts in a value and does nothing else.

## Decisions

### 1. The form

`${...}` is what people know from shells and from Compose files. The dot tells a
namespace from a variable, because the name of a variable holds none.

`environment.id` looks like a variable of a namespace `environment`, so that name
has to be kept free. Taking another name away later would break the config of
somebody who uses it. So the words that a reference may need one day are kept
from the start:

| Words | For |
| --- | --- |
| `environment` | `${environment.id}`, in this change |
| `shell` | variables of the shell, in `add-shell-references` |
| `resource`, `vault`, `secret` | databases and secret values, in later changes |
| `project`, `worktree`, `namespace`, `wtctl` | facts that wtctl knows |
| `env` | nothing. It is what people would write for `environment` or `shell`. |

`server`, `database` and `port` are not among them, because apps have such names.
Giving a word back is always possible.

*Alternative:* a second separator, as in `${environment:id}`. No name would have to
be kept, but everybody would have to remember which of the two goes where.

`${HOME}` does not fall back to the shell. A misspelt `${PROT}` could then find
some variable of the caller, and the same config would give different values in a
terminal and to an agent.

### 2. The dollar sign

A `$` that is not followed by `{` is an ordinary character, so a password or a
regular expression can be written as it is. Compose asks for `$$` in place of
every `$`, and people forget it.

The text is read from left to right, and `$${` is always the text `${`. So a `$`
directly before the value of a reference cannot be written. If somebody needs
that, a variable that holds only `$` does it.

### 3. Checking

`wtctl-config` checks references when all files of the project are read, because
they go across files. This is part of what every command does, and not only
`validate`: the config on the base branch may never have been validated, and
`exec` must not run in a circle.

| Found | Reported at |
| --- | --- |
| A form that is none of the three | the variable that holds it |
| Something that does not exist | the variable that holds it |
| A circle | its first variable by name, with the circle in the message |

```
wtctl.yaml:9: namespaces.api.variables.HOST: it refers to itself:
api.HOST -> api.BASE_URL -> web.API_URL -> api.HOST
```

In the output, this is one line. If circles share a variable, one of them is
reported, and the next one shows when that is solved.

What does not exist and circles are looked for only in a config without any other
problem. Many mistakes keep variables out of what wtctl knows: a file that cannot
be read to its end, a setting that is there twice, an app without a name, or a
misspelt `variables`. Each correct reference to such a variable would be reported
too, often in another file. So these problems may show only once the others are
solved. A wrong form does not depend on anything else, and is always reported.

### 4. The order

The check walks from each variable to those it refers to, with a list of its own
in place of recursion. So a chain of any length needs memory, and not the stack
of the program. Each variable is visited once. The walk ends with an order in
which every variable comes after those it refers to, or with a circle.

The config keeps this order. Putting in the values is then one pass through it,
and each value is worked out once, however many variables refer to it. Only the
variables that the namespace needs are worked out.

*Alternative:* replacing references in the text again and again until none is
left. It has to guess when it is in a circle, and it would take `${B}` for a
reference when `$${B}` meant the text.

### 5. The longest value

With references, a short config can describe a value of any length: if each of 40
variables holds the next one twice, the last is doubled 40 times. wtctl would
use up the memory.

Linux accepts at most 128 KiB for one variable, with its name, the `=` and the
end. So nothing is lost if wtctl stops there. It is an error of its own, because
the config breaks no rule, and the value can come from elsewhere later. macOS has
a limit only for all variables together. The limit of Linux holds there too, so
that a config that works on one system works on the other.

A text without references can be too long as well. It fails as before, when the
system refuses to start the program.

### 6. Platforms

Nothing here differs between systems.

### 7. Tests

- **In `wtctl-config`:** one table of texts with their parts, or what is wrong
  with them; and one of configs with circles, missing names and two ways to the
  same variable.
- **In `src/orchestrator/`:** a chain of 10,000 variables, values that double,
  and a value that looks like a reference.
- **Through the binary:** `exec` in one namespace with the port of another, and
  `validate` with a circle through two files.

## Risks / Trade-offs

- [A value that holds `${` on purpose, such as a template for another program,
  stops working] → The error names the line, and the message says to write
  `$${`.
- [A variable in a namespace that nobody uses has a wrong reference, and every
  command fails] → This is so with every rule of the config. It shows the first
  time anybody runs a command.
- [A reference to a variable of another app ties the two together] → That is the
  purpose, and the namespace in the reference shows it.
