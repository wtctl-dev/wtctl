# Proposal

## Why

wtctl has run on a Mac for the first time. It works there, but the test has found five faults that are worth fixing before the first
release. None of them loses data:

1. **A command fails when the server exits at that moment.** On Linux, wtctl notices this and asks again. On macOS, it fails with
   `server_unreachable`, because the connection ends in another way there.
2. **A restart takes 10 seconds with auto-start on,** when the server was started less than 10 seconds before. launchd starts a program no
   more often than that, unless it is told otherwise. `wtctl server start` and a server that has crashed are as slow.
3. **The log blames another user.** When a command of the user is interrupted, the server can write `refused a connection from another
   user`. It reads like a break-in.
4. **`wtctl cleanup` fails in a worktree whose repository is gone, with git 2.56 or newer.** Git describes this in other words since then.
   This is so on Linux too.
5. **A file that is locked in the Finder stops the copy of its folder.** The part that was copied is locked as well, so `wtctl detach`
   fails until somebody unlocks it by hand.

18 tests also fail on macOS, one of them with Postgres. One has found the first fault, and the others rely on how Linux, Docker on Linux or
an older git behaves.

## What Changes

- When the server closes the connection without an answer, a command asks again, as it does after a reset. This is the same on Linux and
  macOS.
- launchd may start the server again after one second.
- The server no longer logs that it has refused another user when the caller is already gone.
- wtctl understands both ways in which git says that the repository of a worktree is gone.
- A locked file is copied in full, and the copy is not locked.
- The tests pass on macOS.

### Out of scope

- More than 128 connections that wait at once on macOS. wtctl then says that no server is running. This was seen only while the server was
  paused. 200 commands at once have worked.
- The path in the message for a broken worktree. Git 2.54 and 2.55 print `(null)` in its place.
- Running the tests on macOS in CI.
- What a test of Compose, and of the example apps that need it, may still find on macOS.

### Requirements delivered

None are new. It corrects what SRV-2, SRV-3, SRV-14, CAC-4 and CLI-4 have delivered in phase 1.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `server`: a server that exits before it answers, how soon a supervised server is back, and what the log says of a refused connection.
- `copying`: files that are locked.
- `environments`: `cleanup` in a worktree whose repository is gone, with any version of git.

## Impact

- **Code:** `src/cli/client.rs`, `src/cli/git/mod.rs`, `src/server/mod.rs`, and `endpoint.rs`, `copy.rs` and `auto_start/launchd.rs` in
  `crates/wtctl-platform`.
- **Dependencies:** none.
- **Public interface:** none. Those who have auto-start on already have to run `wtctl server auto-start on` once more on macOS to get the
  quick restart.

## Depends on

None.

It is one change at the request of the maintainer, although it touches three capabilities. Its parts do not depend on each other.
