# Design

## Context

`wtctl vault set` is the only command that asks for something. It reads a hidden value from the
terminal, and fails with `no_terminal` when standard input is none. `add-resource-records` lets the
CLI list the resources of an environment.

## Goals / Non-Goals

**Goals:**

- One way to ask, which later commands use too.

**Non-Goals:**

- Protection from a person who types `y` without reading.

## Decisions

### 1. When the question comes

It comes after every check that can fail, and before the first change. So nobody says yes to a command
that then refuses, such as `detach` in a copy, or `cleanup` with the ID of an attached environment.

`detach` in a worktree that is not attached has nothing to remove, and does not ask. An attached
worktree always gets the question, also without resources: the environment has an ID, ports and
perhaps values of the vault that are gone afterwards. One rule is easier to remember than two.

*Alternative:* asking only when there is a resource. An agent would then learn that `detach` needs no
flag, and fail in the first project that has a database.

### 2. What the question looks like

```
This removes environment k7m2x9qd of /home/me/app-login, with:
  api.dev      postgres
  api.test     postgres
  STRIPE_KEY   value of the vault for this environment
Its data cannot be brought back. Go on? [y/N]
```

The values are those of the vault for this environment, for whichever project, because all of them go
with it. `wtctl vault list` shows only those of one project, and counts as a use of the environment. So
the server gets a request of its own, which returns the names alone.

It is written to standard error, so that standard output keeps only the result, with and without
`--json`. The answer is read from standard input. Both have to be a terminal: with
standard error in a file, nobody would see the question, and the command would seem to hang. What was
typed before the question is discarded, as in `vault set`. `cleanup` prints one such block for each
environment, and one question.

`cleanup` leaves out the IDs that the server does not know. They fail afterwards, as before. When it
knows none of them, there is no question.

### 3. Between the question and the removal

Another command can add a resource while the question is on the screen. `detach` removes it too. This is
rare, and the environment was to go in any case.

The question can be open for long, so what was checked before it is checked again after a yes. `detach`
fails when the worktree has another environment by then, because nobody agreed to lose that one, and its
folder would go with the old one. `cleanup` fails when a worktree has one of the environments again.

### 4. The error codes

`no_terminal` says that nobody can be asked, as in `vault set`. `not_confirmed` says that somebody was
asked and did not agree, or agreed to something else than what is there by now. An agent has to tell the two apart: the first is solved with the flag, and the
second is a decision of a person. Both have the exit status 1.

### 5. The flag

`--yes` and `-y` are declared once and used by both commands, as `--namespace` is.

### 6. Platforms

Finding out whether standard input is a terminal is in the standard library, and works on Linux, macOS
and Windows. Discarding what was typed is in `wtctl-platform`. It uses `tcflush`, and Windows has
`FlushConsoleInputBuffer` for it.

### 7. Tests

- The tests that run `detach` and `cleanup` add `--yes`. One of each runs without it and fails.
- The answers are tested on the function that reads them: `y`, `YES`, nothing, `n`, and the end of the
  input.
- One test runs `detach` on a terminal, as those of `vault set` do.
- A snapshot holds the message for an environment with a resource and a value of the vault. The resource
  is of a kind that wtctl does not know, and is recorded through the socket.

## Risks / Trade-offs

- [Every script and agent that runs `detach` breaks] → There is no release yet. The message names the
  flag.
- [Agents always pass `--yes`, and the question protects nobody there] → It is for people. An agent is
  told by the skill when to detach.
