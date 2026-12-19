# Design

## Context

`add-server-socket` gives a server that runs in the foreground, writes its
log on standard error, and stops on a `stop` request or a signal. The CLI
can ask whether a server is running and learn its version.

Two rules from `docs/constitution/rust.md` shape this design:

- A process is started only in `wtctl-exec`. Clippy enforces it. The crate
  does not exist yet.
- There is no `unsafe` code. The usual way to give a child process a
  session of its own, a hook that runs between fork and exec, needs it.

See `proposal.md` for the motivation, and `specs/server/spec.md` for the
behaviour.

## Goals / Non-Goals

**Goals:**

- A detached server is the foreground server, started differently. There is
  one server code path, and `wtctl server` has no flag for it.
- When `start` returns successfully, the next command can rely on the
  server.
- When `start` fails, the user is told where to look.

**Non-Goals:**

- Supervision. A detached server that crashes stays down until someone
  starts it again. `add-server-auto-start` adds supervision.
- A general way to run programs. `wtctl-exec` gets only what `start` needs.

## Decisions

### 1. `start` runs the same binary as a foreground server

`start` starts its own executable, found with `current_exe`, as
`wtctl server`. That is the command of `add-server-socket`, with no flag and
no other sign that it was started this way. The server does not know, and
has no need to know, whether a person or `start` ran it.

The child is started with:

- a process group of its own, as decision 2 describes;
- standard input and standard output closed to it;
- standard error appended to the log file;
- the state directory as its working directory, so that it never keeps a
  worktree's directory in use;
- the caller's environment unchanged, so that the XDG variables give it the
  same directories as the CLI.

*Alternative:* a separate code path that turns the running CLI into a
server. It is rejected because it would be a second way to start a server
that tests would have to cover.

### 2. The server gets a process group of its own

A terminal acts on the group of processes in its foreground. An interrupt
typed there goes to that group, and so does the hangup when the terminal is
closed. `start` therefore starts the server in a new process group, which is
never the terminal's foreground group. Neither signal reaches it.

The standard library can ask for the new group safely when it starts a
process, so nothing has to happen inside the server, and `wtctl server`
needs no flag.

This was tried on Linux before it was written down. Of two programs started
from one terminal, the one in its own group was still running after the
terminal closed, and the other was not.

*Alternatives:*

- *A new session for the server.* It cuts every tie to the terminal, which
  a new group does not. But the parent cannot ask for it without `unsafe`:
  the standard library's own option is not stable. The server would have to
  do it to itself, and so would have to be told that it is the detached one,
  by a flag or a variable. The maintainer ruled that out: `wtctl server` has
  no such switch.
- *Leave the group alone and have the server ignore the hangup.* A
  foreground server whose terminal closed would then live on with nobody
  watching it.

### 3. `wtctl-exec` starts the child

The crate is created with one function: start a program with the
arrangement in decision 1 and return its handle without waiting for it. It
uses the standard library's `Command`, and holds the one lint exception for
it. The new process group is a Unix setting, so `wtctl-platform` applies it
to the command that `wtctl-exec` is about to start.

The child also gets none of the files its caller had open. A server that kept
them would hold a caller's file lock, or the end of a pipe a tool waits on,
until it stops. `wtctl-platform` marks them to be closed, with the `close_fds`
crate. Doing that needs `unsafe` code, which wtctl does not have.

Starting a process is a single short call, so it does not block the runtime
in any way that matters. The crate gains the general "run and wait" function
when the first change needs one.

### 4. `start` waits until the server answers

```
 start
   |-- ask for status --> same version running      --> started: false
   |                  --> it is stopping           --> wait for its exit
   |                  --> another version running   --> fail: version_mismatch
   |                  --> not running:
   |-- prepare the log file
   |-- start the child
   |-- every 50 ms, for at most 10 seconds:
   |       the server answers a status request  --> started: true
   |       the child has exited, and no server
   |         answers for another second         --> fail: server_start_failed
   +-- time is up: end the child                --> fail: server_start_failed
```

The failure message names the log file, because the child's own reason is
there and nowhere else.

Two `start` commands at the same moment each start a child. The lock from
`add-server-socket` lets one child win, and the other exits. Both commands
then find a server that answers, and both succeed. The spec's `started`
therefore means "a server is now running that was not when the command
began", and not "this command's child is the server". The child that lost can
exit before the winner listens, which is what the extra second is for. The
price is that a real failure takes a second longer to report.

A child that has not answered in time is killed. Otherwise a server could come
up after its caller was told that there is none, or a stuck one could hold the
lock for good.

A stopping server still answers, for up to 5 seconds. Its reply to `status`
now says that it is stopping, and it keeps that connection open until it
exits, as it does for `stop`. This field passes only between a CLI and a
server of the same version, so it is not part of what every release must
understand. `wtctl server status` still reports such a server as running.

A server that exits resets the connections it has not answered. The CLI then
connects again, at most twice, and so learns whether a server is still there.
Without this, commands that run beside a `restart` can fail with
`server_unreachable`.

### 5. The log file

`wtctl-platform` opens `server.log` in the state directory for appending,
with mode `0600`, creating the directory if needed. If the file is larger
than 1 MiB, it is first renamed to `server.log.old`.

`start` takes the server's lock for the moment of the rename, and leaves the
file alone when it cannot. So the log of a running server stays in its place,
and of several `start` commands only one moves the file.

Renaming at start, and never while a server runs, keeps the server free of
any code for log files: it writes on standard error, and `start` decides
where that leads. The server logs a few lines an hour at most, so the limit
is only passed between starts.

The server logs with the `tracing` crate, and `tracing-subscriber` writes
each line on standard error. A line starts with the time in UTC and the
level, such as `2026-12-19T21:04:05.123456Z  INFO`. The subscriber formats
the time itself, so no date and time crate is needed.

A server that cannot start ends with the error of `wtctl server`, and that
line carries no time. The `cli` spec fixes the form of a failure, and the
server does not know that its standard error is a log file.

*Alternative:* write the lines, and work out the date, by hand. It avoids two
dependencies, but it is code to keep and test that `tracing` gives for free.

### 6. `restart` is `stop`, then `start`

`restart` runs the stop of `add-server-socket`, which works across versions
and returns only once the old server is gone, and then the start above. No
server answers in between, for a moment. That is harmless: the server keeps
nothing between requests, and a command that falls into the gap fails with
`server_not_running` and can be run again.

### 7. The two messages

The message of `server_not_running` now says to run `wtctl server start`,
and the message of `version_mismatch` says to run `wtctl server restart`.
The specs fix only that each message says what to do, so no requirement
changes.

### 8. A server without its socket exits

Something other than wtctl can remove the socket while the server runs: a
cleanup of the runtime directory, or a login manager that clears it when the
user logs out. A detached server can outlive that, and would then be stuck:
`status` and `stop` find no server, and `start` fails because the old one
still holds its lock. Only killing the process by hand would help.

So every 5 seconds the server checks that the path of its socket still names
the socket it created, by comparing device and inode. If not, it logs the
reason and stops the same way as for a signal. Whatever is at the path by then
is not its own, so it leaves that alone. The next `start` works.

This holds for every server, not only a detached one, because there is one
server code path. It is added here because a detached server is the one that
meets the problem.

Until the next check, `start` can still fail with `server_start_failed`.
Running it again a few seconds later works.

*Alternatives:*

- *Create the socket again.* It is rejected because the lock file beside the
  socket may be gone too, so another server could have taken the place, and
  because the directory may not exist any more.
- *Ask the system to report changes to the directory.* Linux and macOS do
  that in different ways, and one file check every 5 seconds costs nothing
  that matters.

### 9. Platforms

Process groups are Unix-only. The setting lives in `wtctl-platform`, behind
one function that says "keep this program apart from the terminal". On
native Windows the same function would set a creation flag on the child
instead.

File modes are Unix-only as well. `add-server-socket` already names their
Windows counterpart.

### 10. Tests

The integration tests use the private directories of `add-server-socket`,
and stop any server they started. They cover these:

- `start` with no server, then `status`, then `start` again, in JSON.
- `restart` with and without a running server.
- `stop` on a detached server.
- `start` fails with `server_start_failed` and names the log file. The test
  points `XDG_RUNTIME_DIR` below a regular file, so the server cannot create
  its socket.
- The log file holds the "listening" line and has mode `0600`, and a log
  larger than 1 MiB is moved aside.
- A listener in the test that answers with another version: `start` fails
  with `version_mismatch`.
- The socket of a running server is removed: the server exits with status 0,
  and `start` then works. With a file put in its place, that file is still
  there afterwards.
- `start` while a server is stopping waits for its exit, and starts a new one.
- A program started by `wtctl-exec` is in a process group of its own, and gets
  none of its caller's open files. These are unit tests in the crate, because
  a mistake here shows only when a terminal is closed or a lock stays held.
- A server that never answers is killed. This is a unit test as well, so that
  it need not wait for 10 seconds.

`restart` across versions is covered by those parts together: `stop` across
versions is tested in `add-server-socket`, and what follows is the plain
`start`.

No automated test closes a terminal. That the server outlives its terminal
is checked by hand once, on Linux. The check on macOS comes later, together
with the rest of the work on macOS.

## Risks / Trade-offs

- [On a Linux system set to end a user's processes at logout, a detached
  server ends then too] → It is started again by hand, or at login with
  `add-server-auto-start`.
- [The server stays in the session of the terminal that started it, so
  something that signals a whole session, and not only its foreground
  group, would still end it] → Neither system's terminals do that when they
  close. The by-hand check confirms it on Linux. On macOS it is not confirmed
  yet. A new session is the way out if a case turns up.
- [The server inherits the environment of whatever ran `start`, such as an
  agent's shell] → The server uses its environment only to find its
  directories. Unattended work will use the environment recorded when an
  environment was attached.
- [`current_exe` can name a file that has since been replaced or removed]
  → `start` then fails to start the child and says so. Running `start`
  again from the installed binary works.
- [Two `start` commands at once both report `started: true`] → Both
  statements are true for the caller: a server is running that was not
  before.

## Open Questions

- The 10 second wait and the 1 MiB limit are first guesses. The limit is in
  the spec, so changing it is a spec change, but a small one.
