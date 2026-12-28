# Design

## Context

`attach` makes the values, checks the resources, copies files, creates the resources and writes the env files, in this order.
`cli/env.rs` works out the variables that `exec` hands to a program, and `wtctl-exec` starts it in the place of wtctl. The
server keeps the environment and its resources. A resource is ready or unfinished, and nothing says whether anybody has filled it.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- An environment whose hooks have not succeeded never looks finished to `attach` or `status`.
- What a step gets can be reproduced by hand.
- A project without hooks notices nothing, and pays for nothing.

**Non-Goals:**

- Knowing what a step does, or whether it is safe to run twice.
- Guarding against two commands in the same worktree at the same time. This is as for resources.

## Decisions

### 1. A folder, and nothing in the config

The config in force is that of the base branch, and scripts belong to a branch. With a list in the config, an older branch would
lack a script that the config names, and a new one could not be tried without `attach --config`. With a folder, both come from
the same place.

*Alternative:* a setting `hooks` in the config. It would show hooks where everything else is declared. `wtctl validate` lists the
steps instead.

### 2. Names decide, and mistakes are loud

The usual weakness of such folders is a file that silently does not run. So a name that starts with a digit has to be a proper step, and a
step that is not executable is an error. Names without a digit are free for helpers. Names that end in `~` are backups of editors, which
keep the executable bit.

The folders are listed and compared by name, and not opened by name. Otherwise `After-Create` would work on the filesystem of macOS and
not on that of Linux.

A step may be a symbolic link to an executable file. The script could do whatever such a link can, so refusing links would protect nobody.
`.wtctl` itself stays refused when it is a link, also in the folder of an app, where it is a mistake. A hook that is no folder is one too, such as a
file or a link that leads nowhere. Otherwise its steps would silently not run.

### 3. The server keeps what has succeeded

A table holds one row for each environment and namespace whose create hooks have succeeded, and each resource has a mark `is_new`.

- Hooks are due when there is no row, or when a resource of the namespace is new. `attach` also counts those that it is about to create,
  because `before-create` comes first.
- `RecordResource` sets the mark. The server does it in the step in which it records the resource, so no crash can lose it.
- `RecordResource` also deletes the row of the namespace. The hooks so stay due when they fail and the new resource, whose mark goes with it,
  is then dropped from the config.
- A resource that was there before the mark counts as new, because no hook has ever run for it.
- Before the first step of `before-create`, the request `BeginHooks` deletes the row of the namespace. The new resource is not recorded yet. If
  the step fails and the config then goes back to the old settings, nothing else would keep the hooks due.
- After the last step of `after-create`, the request `FinishHooks` writes the row and clears the marks of the resources that the steps were told about.
- The request `ReadHooks` gives the namespaces with a row. The mark comes with the resources, which `attach` reads anyway.

The CLI finds the steps first. Without any, it sends none of these requests, so the hooks stay due, and a first hook that comes later runs at the next
`attach`. Its steps have to be safe for a database with data in any case.

*Alternative:* recording what is due, in place of what is done. The server would have to know the namespaces of the config when it creates an
environment.

*Alternative:* a file in `.wtctl/local`. The marks of the resources and the records of the resources could then disagree after a crash.

*Alternative:* remembering each step that has succeeded. A corrected step, a renamed one and a rebuilt database would each need a rule of
their own.

### 4. One way to the variables

The part of `cli/env.rs` that works out the variables gets the config and the environment from its caller, and `attach` uses it for each namespace
and hook. `exec` adds the four variables of the worktree in the same function, so a step and a program cannot get different ones. They are not
part of `Env`, because `env` does not print them.

`exec` has to ask git for the branch and the main checkout, which it did not before. Both questions run at the same time.

`attach` does not start `wtctl exec` as a second process. That would find the config and the environment anew for each step, and would print
the same warnings again.

`WTCTL_` is a prefix that the config refuses for variables, so there is no clash.

### 5. Running a step

`wtctl-exec` gets a function that starts a program in a folder with changed variables, no input, and both of its streams on the standard error of
wtctl, and waits for it. The step stays in the process group of wtctl, so Ctrl-C reaches both.

The kernel reads the first line of the file to find the interpreter. A script without `#!` cannot be started this way on Linux. The message
then says that the first line has to name the interpreter.

### 6. Inside a step

`attach` in a step would find the hooks due and start the same step again. A program that finds `WTCTL_HOOK` knows that it runs in one. `exec`,
`env` and `status` work as ever, because the environment is there.

A step can leave a program running in the background, which then has the variable for good. The message names it, so that a person can
unset it.

### 7. Failures

A failed `before-create` could take the new environment back, as a failed check does. It stays, because the step may have made something
that depends on the environment, and because `wtctl exec` needs one to try the step.

What `attach` had to warn about by then, such as a removed resource, is shown with the error, as after a failure of an env file.

### 8. Platforms

- The executable bit and the line `#!` exist on Linux and macOS. The check for the bit is in `wtctl-platform`. On native Windows, the ending of the
  file would have to name the interpreter. Nothing in the names of steps rules this out.
- Names are compared and sorted as bytes, which is the same on every filesystem.

### 9. Tests

Unit tests in the orchestrator cover the names, the order and the mistakes, with a table. A test of the registry covers the row and the
marks. The tests in `tests/hooks.rs` drive the binary with shell scripts as steps, and with a fake `psql`, as in `tests/leasing.rs`, where a
resource is needed. None of them needs a service. One tagged test for Postgres migrates and fills a real database in two worktrees.

## Risks / Trade-offs

- [A step is not safe to run twice, and destroys data] → The error says that the steps start again, and `add-hook-guidance` teaches the rule.
- [wtctl is killed alone, such as by the time limit of an agent, and the step goes on while the next `attach` starts it again] → Accepted. The hooks stay
  due, so nothing is taken for finished.
- [A step waits forever] → It gets no input, so it cannot wait for an answer. Ctrl-C ends it. A time limit would be wrong for a large dump.
- [Hooks of a branch of somebody else run without a question] → `README.md` and `docs/prd.md` name this risk.
- [A step prints a secret] → It gets to standard error, and not into a file of wtctl.
