# Design

## Context

The faults were found on macOS 26.7 with an M1 Pro, at `144d9ec`. For each, a trial fix in a copy of the source has worked there. Postgres
and the example apps in Django and Phoenix were tested there later, and have no fault. Compose, and the apps that need it, were not tested.

## Goals / Non-Goals

**Goals:**

- wtctl behaves the same on macOS and Linux in these five cases.
- `cargo test --workspace` passes on both.

**Non-Goals:**

- A special case for macOS where one rule works for both.

## Decisions

### 1. A connection that is closed counts like one that is reset

`ask` in `src/cli/client.rs` sends a request up to three times when the connection was reset. What a client sees when the server exits:

| The connection | Linux | macOS |
| --- | --- | --- |
| was not accepted yet, or its request not read | reset | closed, or `ENOTCONN` when wtctl looks up the user at the other end |
| had its request read | closed | the same |

`Failure::is_reset` also accepts `protocol::Error::Closed` and `ErrorKind::NotConnected`, and gets a name that fits.

This changes Linux in the last row: a command whose server is killed while it works on the request now asks again. That is safe. The
client cannot tell on macOS whether the server has seen the request, so it has to be safe there anyway, and every request is made to be
sent again: see the comments in `src/protocol/mod.rs`. `is_repeat` marks those that may have been carried out already. After
`NotConnected` while connecting, it is not set, because nothing was sent yet.

On Linux, a connection is reset only when its request was not read as a whole. So this is the first time that a request is sent again there
after it was carried out. The review went through every request for that. Only `rotate` needed a change: the second answer does not name the
values that the first request has removed. The command now compares the names from before with those from after, when it was a repeat.

Whatever closes every connection without an answer still leads to `server_unreachable`, after the third time.

*Alternative:* accepting `Closed` on macOS only. Linux would keep an error that asking again can avoid, and the two would differ.

### 2. launchd waits one second

The property list gets `ThrottleInterval` with the value 1. The default is 10. On the Mac, a restart then took 1.2 seconds, and a server
that was killed was back after 1.1 seconds.

A server that fails each time is then started once a second, and launchd has no limit on the number of starts, with either value. Each start
adds about 200 bytes to the log, which makes 17 MB a day, in place of 1.7 MB. The next `wtctl server start` or `restart` moves a large log
aside. This is accepted, because no command that needs the server works meanwhile, so somebody notices.

`ThrottleInterval` does not become one of the `essentials` of the registration. Otherwise `restart` would refuse the registrations that
there are.

On Linux, nothing changes. `systemctl reset-failed` already lifts the limit of systemd before a start.

### 3. A caller that is gone

`Caller` in `endpoint.rs` gets a third kind, `Gone`, for `NotConnected` from `is_same_user`. The server drops the connection and logs
nothing. It still refuses to do what such a caller has asked, because it does not know who it was. Any other failure still counts as
another user.

On Linux, the user of a caller that is gone is known, and its request is handled as today.

### 4. Both messages of git

`place` in `src/cli/git/mod.rs` looks for `not a git repository: `, and now also for `gitfile does not point to a valid repository: `, which
is in `setup.c` of git since 2.56.

*Alternative:* reading the `.git` file. It would not depend on words, but wtctl would have to find the root of the worktree by itself, and
follow the rules of git for it.

### 5. A locked file is copied in full

A clone on APFS also gets the flags of the file. One with `uchg` can then not be changed or deleted. `clone_file` for macOS looks at
`st_flags`, and does not clone a file that is locked or can only be appended to, whether its owner or root has set that.

`fs::copy`, which copies in full, also clones on macOS when it can, and keeps the flags when it cannot. For a locked file, `copy_file`
therefore copies the content with `io::copy`, and then sets the permissions. Every other file is copied as today, so it keeps its extended
attributes. The copy of a locked file does not have them.

*Alternative:* cloning the file and taking the flags off. It takes a system call that neither the standard library nor `rustix` has, and so
a new dependency, for a rare case.

### 6. Platforms

Everything that is only for macOS is in `wtctl-platform`. On Windows, a named pipe that is closed has errors of its own, which would be
mapped there as well. A read-only file is the closest that Windows has to a locked one.

### 7. Tests

- **Asking again:** `a_removal_whose_answer_was_lost_is_reported` gets a server that reads the whole request before it exits. This covers
  the new case on Linux too. `connections_that_are_all_closed_without_an_answer`, which had one connection, checks that there are three. What
  `rotate` says after a repeat is checked by hand, with a program between the command and the server that drops the first answer.
- **A caller that is gone:** a unit test in `endpoint.rs` connects, closes and only then accepts. It must not be another user. Only macOS
  can fail it.
- **Git:** a test runs `cleanup` with a program in place of git that prints the message of 2.56.
- **A locked file:** a test for macOS copies one, and deletes the copy.
- **launchd:** the test of the property list has the new line. The time it takes is checked by hand.

These tests change only for macOS or a newer git, and not in what they check on Linux:

- The helper for terminals reads the settings from the other side of the terminal. Once the program has ended, macOS no longer gives them on
  its own side.
- `an_instruction_file_that_cannot_be_changed_is_a_warning` uses another limit on macOS, where that of Linux does not hold for a file that
  is appended to. That a half-written block is taken back is therefore checked only on Linux.
- `a_broken_worktree_is_not_taken_for_no_worktree` does not compare the words of git.
- `tests/compose.rs` uses `/usr/bin/true`, because macOS has no `/bin/true`.
- `a_server_that_an_app_cannot_reach_is_an_error_of_attach` opens a Unix socket of its own, and passes everything on to the server. Docker
  Desktop does not let a program on the Mac use a socket that is in a container. The script no longer has to share one, and the test no
  longer needs port 5432 to be free.

## Risks / Trade-offs

- [`rotate` is sent again after it was carried out] → The values are replaced twice, and nobody has used the first ones.
- [`vault remove` is sent again, and the value was never there] → The command says that it has removed the value. The spec of the vault asks
  for this, because it cannot tell the two apart.
- [`server stop` is sent again, and the server is gone] → The command says that no server was running. None is running after it, which is what
  was asked for.
- [Git changes its words again] → `cleanup` fails with `git_failed` in such a worktree, and works in any other folder.
