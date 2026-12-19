# Design

## Context

After `add-server-start`, a server is the foreground `wtctl server`, started
either in a terminal or detached by `wtctl server start`. It writes its log
on standard error, exits with status 0 when it is stopped on purpose, and
can be stopped through its socket whoever started it.

Those three properties are what a service manager needs. systemd and launchd
both run a foreground program, capture its standard error, and can tell a
clean exit from a failure.

Two rules from `docs/constitution/rust.md` shape where the code goes:

- What differs between operating systems lives in `wtctl-platform`.
- A process is started only in `wtctl-exec`, which may depend on
  `wtctl-platform`, and not the other way round.

See `proposal.md` for the motivation, and `specs/server/spec.md` for the
behaviour.

## Goals / Non-Goals

**Goals:**

- The server needs no new code to run under a service manager.
- `stop`, `start` and `restart` behave the same whether auto-start is on or
  off.
- Everything wtctl writes outside its own directories is one file, which
  `off` removes.

**Non-Goals:**

- Managing the service manager. wtctl registers one service and asks for it
  to be started. It does not read the journal or repair a broken user
  session.
- Service managers other than systemd and launchd.

## Decisions

### 1. What is registered

**Linux**, a unit file at `~/.config/systemd/user/wtctl.service`, whatever
`XDG_CONFIG_HOME` says:

```
[Unit]
Description=wtctl server

[Service]
Type=exec
ExecStart="/path/to/wtctl" server
Restart=on-failure
StandardError=append:/data/state/wtctl/server.log
Environment="XDG_STATE_HOME=/data/state"
Environment="XDG_RUNTIME_DIR=/run/user/1000"

[Install]
WantedBy=default.target
```

The example is for a user whose shell has `XDG_STATE_HOME` set to
`/data/state`.

The place depends on `HOME` alone, because `XDG_CONFIG_HOME` can differ
between two shells of one user, and between a shell and systemd. `off` in one
shell would then miss what `on` did in another. `on` gives systemd the full
path of the file, so systemd finds it even when it looks for units elsewhere.
It then makes a link to the file, which `disable` removes.

**macOS**, a property list at `~/Library/LaunchAgents/dev.wtctl.server.plist`
with the label `dev.wtctl.server`:

| Key | Value |
| --- | --- |
| `ProgramArguments` | the path of wtctl, then `server` |
| `RunAtLoad` | true |
| `KeepAlive` | `SuccessfulExit` set to false |
| `StandardErrorPath` | `server.log` in the state directory |
| `EnvironmentVariables` | the directory variables, as below |

`Type=exec` makes a start fail at once when the binary is gone. By default,
systemd reports such a start as a success, and wtctl would wait for an answer
that never comes, and then name a log that holds nothing about it.

A path that holds a control character, or is not UTF-8, fits in neither file.
systemd also refuses to run a program whose path holds a quote or a backslash.
In both cases `on` fails with `auto_start_failed` before it changes anything.
systemd ignores the path of a log that has `..` in it, so that path is
resolved first.

Both name the binary that ran the command, found with `current_exe`. Running
`on` again rewrites the file, which is how a registration is brought up to
date after wtctl has moved.

### 2. Restart on failure only

`Restart=on-failure` and `KeepAlive` with `SuccessfulExit` set to false mean
the same thing: start the server again unless it exited with status 0.

The server already exits with status 0 after `wtctl server stop` and after
the terminate signal. So a deliberate stop stays stopped, a crash is
repaired. `stop` needs the service manager in one case only: when no server
answers, because then one may have failed a moment ago and be about to be
started again. `stop` cancels that. It ignores a service manager that cannot
be reached, since it has to succeed without one. The install
script's stop during an upgrade works the same way: the server stays down
until the next `start` or login, and then runs the new binary.

A server that cannot start, for example because another server holds the
lock, exits with a failure like any other. wtctl tells the service manager
nothing more about it. Whether to try again, and how often, is the service
manager's own rule: systemd gives up after a few quick failures, and launchd
keeps trying at intervals.

systemd counts every start for that rule, so the fifth `restart` within ten
seconds would be refused, after the old server was stopped. `start` and
`restart` therefore clear the count first, with `reset-failed`.

A server that lost its socket used to exit with status 0, and would now stay
down. It exits with a failure instead, with the error code
`server_socket_lost`.

*Alternative:* a separate exit status for "cannot start", which the service
manager is told not to restart on. It is rejected because the maintainer
chose the plain rule: the server fails, and the operating system decides
what happens next.

### 3. The directory variables are written into the registration

A service manager starts the server with its own environment, not the
user's shell. A user who sets `XDG_STATE_HOME` in a shell profile would get
a server that looks elsewhere, and on macOS, where the socket lives in the
state directory, the CLI would never find it.

So `on` always writes both `XDG_STATE_HOME` and `XDG_RUNTIME_DIR` into the
registration, on both systems, with the directories that the CLI itself
uses. When a variable is unset in the shell, that is the directory the CLI
falls back to. Leaving the variable out would not do: systemd sets
`XDG_RUNTIME_DIR` by itself, and the user may have set `XDG_STATE_HOME` for
systemd and not for the shell.

The log path in the registration is worked out from the same values.

### 4. Describing is separate from doing

`wtctl-platform` cannot start a process, so it only describes a
registration: the path of the file, its content, and the commands to
register, start and remove it, each as a program name and a list of
arguments. The `auto-start` command in `src/cli/` writes or removes the file
and runs the commands through `wtctl-exec`.

`wtctl-exec` gains its second function: run a program, wait for it, and
return its exit status and what it wrote on standard error.

| Step | Linux | macOS |
| --- | --- | --- |
| Can a service manager be reached? | `systemctl --user show-environment` | `launchctl print gui/<uid>` |
| Register | `systemctl --user daemon-reload`, then `enable --quiet <file>` | `launchctl bootstrap gui/<uid> <file>` |
| Start | `systemctl --user reset-failed wtctl.service`, then `start wtctl.service` | `launchctl bootstrap gui/<uid> <file>`, then `kickstart gui/<uid>/dev.wtctl.server` |
| Stop, when no server answers | `systemctl --user stop wtctl.service` | `launchctl bootout gui/<uid>/dev.wtctl.server` |
| Remove, while the file is there | `systemctl --user disable --quiet --now wtctl.service` | `launchctl bootout gui/<uid>/dev.wtctl.server` |
| After the file is gone | `systemctl --user daemon-reload`, then `reset-failed wtctl.service` | nothing |

Some of these fail when there is nothing to do, for example because the user
has disabled the service with the system's own tools. The description says
which failures are harmless: exit status 5 for `stop` and `disable --now`, 3
for `bootout`, and any for `reset-failed` and for the `bootstrap` in the row
"Start", because the command that follows shows whether there is a problem.

The description is plain data, so its text can be tested on any system
without a service manager.

### 5. `on`, step by step

1. Ask whether a service manager can be reached. If not, fail with
   `auto_start_unavailable` before anything is written.
2. Wait for the lock on `auto-start.lock` in the state directory. `on` and
   `off` hold it until they end. Without it, two at once could each remove
   what the other has just registered.
3. Work out what the file has to hold, which can fail.
4. Note whether a server answers, and what an existing file holds.
5. Stop a running server through its socket. A server started by hand holds
   the lock, and the one the service manager starts would fail against it.
6. If a registration exists, remove it from the service manager, so that the
   new file is read.
7. Write the file, register it and start the server.
8. Wait until a server answers, as `start` does.

If step 6, 7 or 8 fails, the command puts back what it noted in step 4: the
earlier registration, and a server if one was running. That server is detached
when there was no registration, or when the earlier one no longer works. The
command fails with `auto_start_failed`, and the message holds what the service
manager wrote, and what could not be put back.

### 6. `off`, step by step

1. If no registration file exists, succeed and change nothing.
2. Ask whether a service manager can be reached. If not, fail with
   `auto_start_unavailable` and change nothing.
3. Note whether a server answers, and what the file holds.
4. Remove the registration from the service manager. This stops a server
   that runs under it.
5. Remove the file.
6. If a server answered in step 3 and none does now, start a detached one as
   `start` does.

The command holds the same lock as `on`, and puts everything back in the same
way when it fails.

Step 6 is why a server is still running after `off`. For a moment in between
none is, which is harmless for the reason `restart` gives in
`add-server-start`.

*Alternative:* leave the server stopped after `off`. It is rejected because
turning off "start at login" should not take away the server a person is
using.

### 7. `start` and `restart` while auto-start is on

When the registration file exists, `start` asks the service manager to start
the service, and then waits for an answer as before. `restart` is still
`stop`, then `start`. A server started this way stays supervised.

If the service manager cannot be reached, as in a shell with no user
session, both commands fail with `auto_start_unavailable`, and the message
says that the service manager could not be reached. Neither starts a server
outside it. `restart` asks before it stops anything, so it never leaves the
user without the server they had. `start` asks first too, so it also fails
when a server is already running.

Both also compare the file with the program and the directories they run with
themselves, before anything is stopped. If they differ, the command fails with
`auto_start_failed` and says to run `on`. Otherwise `restart` from a newer
wtctl would bring the old one back, and `start` in a shell with other
directories would wait for a server it can never find. The rest of the file is
not compared, because the user may have edited it, or another version of wtctl
may have written it.

*Alternative:* write the file again by itself when it differs. It is rejected
because a wtctl built in a worktree would then silently become the one that
starts at login.

*Alternative:* always start a detached server directly. It is rejected
because a server started behind the service manager's back is not restarted
when it crashes, until the next login.

### 8. "On" means wtctl's file is there

`wtctl server auto-start` and `wtctl server status` report `auto_start` from
one fact: whether the registration file exists. Neither asks the service
manager, so both work with no service manager and no server, and both are
fast.

A user who disables the service with the system's own tools, and leaves the
file, is told that auto-start is on. wtctl reports what it registered, and
`on` puts things right.

### 9. Platforms

systemd and launchd are both specific to their systems, and both live behind
the description in decision 4. On Linux without a systemd user manager, such
as some WSL2 setups, containers and distributions with another init system,
`on` fails with `auto_start_unavailable`.

On native Windows, the counterpart is a scheduled task that runs at log on,
described the same way: a definition, and commands to register and remove
it.

### 10. Tests

Registering a real service would stop and replace the server of the person
running the tests, and `systemctl --user` does not follow a test's private
directories. So the plain test run never registers anything.

- **Unit tests** in `wtctl-platform` compare the unit file and the property
  list with saved text, for paths with characters that have a meaning in
  them. A wrong file fails silently at login, which is
  why its exact text is worth a test.
- **Integration tests**, with private directories: `wtctl server auto-start`
  and `status` report `false` when nothing is registered, and `on` with an
  empty `PATH` fails with `auto_start_unavailable` and leaves no file. With
  a registration file placed there by the test and an empty `PATH`, `start`
  fails with `auto_start_unavailable` and no server is running. Scripts that
  stand in for `systemctl` and `launchctl` show that a refused `on` puts back
  what was there, and that a registration of another program stops nothing.
  All tests run with a `PATH` that holds nothing else, so none can reach the
  service manager of the person who runs them.
- **By hand**, on Linux, once before the change is called done: `on`, a
  login, a kill, `stop`, `start`, `restart` and `off`, each followed by
  `wtctl server status`. This runs under a second systemd user manager, with
  directories of its own, so it cannot touch the service of the person who
  checks. Ending that manager and starting it again stands for a logout and a
  login, which do the same to a user's manager. The check on macOS comes
  later, together with the rest of the work on macOS.

## Risks / Trade-offs

- [The by-hand check is the only proof that registration works] → It is a
  task with written steps, for Linux. A tagged test would have to
  replace the developer's own server to run, which is worse.
- [The registration names a path, and breaks if wtctl moves] → `status`
  still reports honestly whether a server is running, and `on` rewrites the
  path.
- [A server the service manager starts at login does not move a large log
  aside, because only `start` and `on` do] → Both commands apply the 1 MiB
  rule whenever they run, and the server logs little.
- [Under launchd, a server that cannot start is tried again for as long as
  the user is logged in, and each try adds lines to the log] → This is
  accepted, as decision 2 says. Every command fails with
  `server_not_running` meanwhile, and `start` names the log, so the cause
  does not stay hidden.
- [On macOS, a user logged in only over SSH may have no session for a
  launchd agent] → `launchctl` then refuses, and the command fails with
  `auto_start_failed` and its words.
- [A systemd user service ends at logout unless lingering is on] → That
  matches "start at login". wtctl does not turn lingering on.
- [Nothing here has run on macOS: not the `launchctl` commands, not their
  exit statuses, and not the property list, whose text alone is tested] → It
  is checked and corrected in the later work on macOS. One question for then
  is whether `bootstrap` can fail right after `bootout`, while launchd still
  removes the old job.

## Open Questions

None.
