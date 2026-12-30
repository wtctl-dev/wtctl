# Proposal

## Why

`wtctl server restart` stops the old server, waits until it has exited, and then starts a new one. Only after the wait, which can take
several seconds, does it look up where its own program is. When wtctl is upgraded in between, Linux gives the path of the old file with
` (deleted)` at its end. The new server cannot be started, and no server is left running:

```
error[server_start_failed]: the server did not start: cannot run /home/me/.local/bin/wtctl (deleted): No such file or directory (os error 2)
```

`wtctl server start` has the same fault when the old server is still stopping. `add-server-start` knew that `start` can fail like this, but
not that `restart` then takes the running server away.

It is also why the test `start_waits_for_a_stopping_server_to_exit` fails when wtctl is built while it runs. This change belongs to phase 1.

## What Changes

- The commands that start a server look up the path of their program first, before they wait for anything. They start the program that is
  at this path when the old server is gone. After an upgrade, that is the new one.
- With auto-start on, the same path is compared with the registration, so `restart` no longer takes an upgrade for another program.

### Out of scope

- An upgrade to another version, while `start` or `restart` waits. The server of the new version runs, but the command is still the old
  one, and fails with `version_mismatch`. The next command is the new one, and finds its server. `auto-start on` fails too, with
  `auto_start_failed`, and puts back what was there. `auto-start off` succeeds, because it only has to leave a server running.
- A program that is gone or was moved. The command fails as it does today.
- `install.sh`, which stops the server before it replaces wtctl, and is not there yet.

### Requirements delivered

None are new. It corrects what SRV-1 and SRV-14 have delivered.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `server`: a wtctl that is replaced while a command waits.

## Impact

- **Code:** `src/cli/server.rs`, `src/cli/service.rs` and `src/cli/auto_start.rs`.
- **Dependencies:** none.
- **Public interface:** none, apart from commands that failed and now succeed.

## Depends on

None.
