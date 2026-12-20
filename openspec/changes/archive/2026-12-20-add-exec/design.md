# Design

## Context

`wtctl env` finds the state of the worktree, the namespace and its variables.
`exec` and `shell` need the same three, and then start a program. All programs
are started through `wtctl-exec`, which so far starts them as children of
wtctl.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A program behaves under `wtctl exec` exactly as without it, apart from the
  variables. That includes test runners that draw on the terminal, servers that
  are stopped with Ctrl-C, and scripts that look at the exit status.

**Non-Goals:**

- Clearing the environment. A program gets everything the caller's shell has.

## Decisions

### 1. wtctl is replaced by the program

On Unix, wtctl asks the system to run the program in its own process, with the
`exec` call. There is then no wtctl any more, so nothing has to pass on
signals, window sizes, job control or the exit status, and the process ID that
a caller knows is that of the program.

The standard library offers this as a safe function, which returns only when it
fails. It also puts back the handling of a closed pipe, which Rust programs
change when they start. That the function does all this is to be confirmed by
the tests.

When the program cannot be started, that handling stays put back, and a closed
pipe would end wtctl before it has reported the error and its status. So wtctl
then handles the signal again.

*Alternative:* starting a child and waiting for it. Every signal would have to
be passed on, and a wtctl that is killed would leave the program running.

### 2. Where the command line of the program starts

At the first word that is not a flag of wtctl. `wtctl exec npm test --json`
passes `--json` to `npm`, as `env` and `nice` do it. Nobody has to remember
`--`, and it works for those who type it.

A flag of wtctl that is written too late, as in
`wtctl exec npm test --namespace web`, goes to the program without a warning.
wtctl cannot know that it was meant for itself.

### 3. Failures of wtctl and of the program

A failure of wtctl has the status 1 or 2, which the program can have too. What
tells them apart is the line `error[<code>]: ` on standard error, or the JSON
document with `--json`.

*Alternative:* the statuses 125 to 127, which `env` and `docker run` use for
their own failures. Programs use them too, so they do not settle it either, and
the `cli` spec promises 1 for every failure but a wrong command line.

### 4. The shell

`SHELL` is started without arguments. With a terminal, it is then interactive
and reads the user's own settings. Without one, it reads commands from its
input. wtctl does not change the prompt, because each shell would need its own
way.

### 5. Platforms

Replacing the process is a Unix facility, and goes into `wtctl-platform`.
Native Windows has none. There, wtctl would have to start a child, wait for it
and pass on its status. `SHELL` does not exist there either, and `COMSPEC` is
the closest to it.

### 6. Tests

Through the binary, with a server: the scenarios of the specs. The sandbox has
only `git` on its `PATH`, so the tests give the program's full path or add it.

## Risks / Trade-offs

- [The settings of an interactive shell, such as `.zshrc`, set a variable that
  the namespace has too] → The shell's settings win, because they are read
  later. `wtctl exec` does not read them.
- [Inside `wtctl shell`, somebody changes to the folder of another app] → The
  shell keeps the variables it was started with. `wtctl exec` in that folder
  sets those of the other app, but does not remove the ones that only the first
  one has.
- [The config changes while a program or a shell is running] → It keeps the old
  values until it is started again, like any program.

## Open Questions

None.
