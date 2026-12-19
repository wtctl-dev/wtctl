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

**Linux**, a unit file at `~/.config/systemd/user/wtctl.service`, or under
`XDG_CONFIG_HOME` when that is set:

```
[Unit]
Description=wtctl server

[Service]
ExecStart="/path/to/wtctl" server
Restart=on-failure
StandardError=append:/data/state/wtctl/server.log
Environment="XDG_STATE_HOME=/data/state"
Environment="XDG_RUNTIME_DIR=/run/user/1000"

[Install]
WantedBy=default.target
```

The example is for a user whose shell has `XDG_STATE_HOME` set to
`/data/state`. Decision 3 says which variables are written.

**macOS**, a property list at `~/Library/LaunchAgents/dev.wtctl.server.plist`
with the label `dev.wtctl.server`:

| Key | Value |
| --- | --- |
| `ProgramArguments` | the path of wtctl, then `server` |
| `RunAtLoad` | true |
| `KeepAlive` | `SuccessfulExit` set to false |
| `StandardErrorPath` | `server.log` in the state directory |
| `EnvironmentVariables` | the directory variables, as below |

Both name the binary that ran the command, found with `current_exe`. Running
`on` again rewrites the file, which is how a registration is brought up to
date after wtctl has moved.

### 2. Restart on failure only

`Restart=on-failure` and `KeepAlive` with `SuccessfulExit` set to false mean
the same thing: start the server again unless it exited with status 0.

The server already exits with status 0 after `wtctl server stop` and after
the terminate signal. So a deliberate stop stays stopped, a crash is
repaired, and `stop` needs no knowledge of the service manager. The install
script's stop during an upgrade works the same way: the server stays down
until the next `start` or login, and then runs the new binary.

A server that cannot start, for example because another server holds the
lock, exits with a failure like any other. wtctl tells the service manager
nothing more about it. Whether to try again, and how often, is the service
manager's own rule: systemd gives up after a few quick failures, and launchd
keeps trying at intervals.

*Alternative:* a separate exit status for "cannot start", which the service
manager is told not to restart on. It is rejected because the maintainer
chose the plain rule: the server fails, and the operating system decides
what happens next.

### 3. The directory variables are written into the registration

A service manager starts the server with its own environment, not the
user's shell. A user who sets `XDG_STATE_HOME` in a shell profile would get
a server that looks elsewhere, and on macOS, where the socket lives in the
state directory, the CLI would never find it.

So `on` writes `XDG_STATE_HOME` and `XDG_RUNTIME_DIR` into the registration,
each when it is set, on both systems. On Linux, systemd sets
`XDG_RUNTIME_DIR` for a user service by itself, and usually to the value the
shell has. Writing it anyway keeps the server and the CLI in agreement when
the shell's value is another one.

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
| Can a service manager be reached? | `systemctl --user show-environment` | always, when `launchctl` can be run |
| Register and start | `systemctl --user daemon-reload`, then `systemctl --user enable --now wtctl.service` | `launchctl bootstrap gui/<uid> <file>` |
| Start | `systemctl --user start wtctl.service` | `launchctl kickstart gui/<uid>/dev.wtctl.server` |
| Remove | `systemctl --user disable --now wtctl.service`, then `daemon-reload` | `launchctl bootout gui/<uid>/dev.wtctl.server` |

The description is plain data, so its text can be tested on any system
without a service manager.

### 5. `on`, step by step

1. Ask whether a service manager can be reached. If not, fail with
   `auto_start_unavailable` before anything is written.
2. Stop a running server through its socket. A server started by hand holds
   the lock, and the one the service manager starts would fail against it.
3. If a registration exists, remove it from the service manager, so that the
   new file is read.
4. Write the file.
5. Register and start.
6. Wait until a server answers, as `start` does.

If step 5 or 6 fails, the file is removed again, and the command fails with
`auto_start_failed`. The message holds what the service manager wrote.

### 6. `off`, step by step

1. If no registration file exists, succeed and change nothing.
2. Note whether a server answers.
3. Remove the registration from the service manager. This stops a server
   that runs under it.
4. Remove the file.
5. If a server answered in step 2, start a detached one as `start` does.

Step 5 is why a server is still running after `off`. For a moment in between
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
user without the server they had.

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
  list with saved text, for a path with a space in it and with and without
  the directory variables. A wrong file fails silently at login, which is
  why its exact text is worth a test.
- **Integration tests**, with private directories: `wtctl server auto-start`
  and `status` report `false` when nothing is registered, and `on` with an
  empty `PATH` fails with `auto_start_unavailable` and leaves no file. With
  a registration file placed there by the test and an empty `PATH`, `start`
  fails with `auto_start_unavailable` and no server is running.
- **By hand**, on Linux and on macOS, once before the change is called
  done: `on`, a login, a kill, `stop`, `start`, `restart` and `off`, each
  followed by `wtctl server status`. The tasks list the steps.

## Risks / Trade-offs

- [The by-hand check is the only proof that registration works] → It is a
  task with written steps, on both systems. A tagged test would have to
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
- [The exact `launchctl` commands cannot be checked on the Linux machine
  this was designed on] → The by-hand check on macOS is the first task that
  must pass there.

## Open Questions

None.
