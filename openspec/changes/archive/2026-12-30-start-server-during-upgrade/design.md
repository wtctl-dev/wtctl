# Design

## Context

- `spawn` in `src/cli/server.rs` and `Service::content` in `src/cli/service.rs` call `std::env::current_exe` when they need the path.
- On Linux, `current_exe` reads the link `/proc/self/exe`. Once the file was removed or replaced, the kernel adds ` (deleted)` to it. On
  macOS, it is the path that the program was started with, whatever has happened to the file since.
- `restart` waits for the old server for up to 10 seconds, and `start` does when a server is stopping. All of these commands also wait for
  the lock of auto-start.

## Goals / Non-Goals

**Goals:**

- An upgrade at the wrong moment does not leave the user without a server.

**Non-Goals:**

- Finding a program that is not at its old path.

## Decisions

### 1. The path is looked up once, at the start of the command

`start`, `restart`, `turn_on` and `turn_off` look it up before anything else, and hand it to what starts a server or compares the
registration. Nothing else calls `current_exe`, so no code can ask too late.

An upgrade between the start of the process and this lookup is still possible, but that takes less than a millisecond, and no server has
been stopped by then.

*Alternatives:*

- *Cut ` (deleted)` off the path.* A file can really have this name, and the text belongs to the kernel.
- *Start `/proc/self/exe` itself.* That runs the old program although the new one is installed, and does not exist on macOS.
- *Look up `wtctl` in `PATH`.* That can be another wtctl.

### 2. The new program is started, and not the old one

What is at the path is what the user has installed, and what every later command will be. When it has another version, the command that
waited is the last one that does not fit. `start` and `restart` say so with `version_mismatch`.

`auto-start` has to leave the servers running that ran before, and one of another version counts. Otherwise `auto-start off` would take
the new server for a failure and register it again, while it runs outside the service manager and would not come back after a crash.
`auto-start on` cannot confirm a server of another version. It fails with `auto_start_failed`, as before, and puts back what was there.

### 3. Platforms

The fault is only on Linux, and in WSL2. The change is the same everywhere, and needs nothing that only Unix has.

### 4. Tests

One test through the binary, with a copy of wtctl in the folder of the test: while `restart` waits, the copy is replaced. It covers `start`
too, which does the same after the wait. With auto-start on, and with another version, it is checked by hand with a stand-in for the
service manager.

`start_waits_for_a_stopping_server_to_exit` stays as it is. With this change, it also passes when wtctl is built meanwhile.

## Risks / Trade-offs

- [An installer that first removes the old file, and writes the new one later, leaves a moment without any] → The command fails as today,
  and `wtctl server start` helps once the file is there.
