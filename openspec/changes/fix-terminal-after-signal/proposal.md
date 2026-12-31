# Proposal

## Why

When a signal ends `wtctl skill install` just as its list appears, two things can go wrong:

- **The terminal no longer shows what is typed.** The user has to run `reset`. The spec promises that the terminal is as it was before.
- **wtctl ends as if somebody had pressed Ctrl-C,** when the signal was another one, such as that of `kill`.

Under heavy load on Linux, the first was seen in 218 of 96,000 runs, and the second in 100 of them. The time in which it can happen is very
short. A test that covers this has also failed on GitHub's Mac with an Intel processor, most likely for the first reason. That stops the build
of a release, so it is worth correcting although it is rare.

This change belongs to phase 1.

## What Changes

- After a signal, wtctl sets the terminal back, waits for 50 milliseconds, and sets it back once more. Only then does it end.
- What is chosen in the list after a signal no longer counts.
- When the signal of Ctrl-C comes together with that of `kill` or of a terminal that closes, wtctl ends with the other one.

### Out of scope

- The question of `wtctl vault set`. wtctl changes the terminal itself there, once, and before it waits for a signal. So nothing can come in
  between.
- A list of our own in place of `dialoguer`.

### Requirements delivered

None are new. It corrects what AGT-1 has delivered.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-skill`: how the terminal is left, and how wtctl ends, when a signal comes while the list is shown.

## Impact

- **Code:** `hidden_cursor.rs` and `signals.rs` in `crates/wtctl-platform`, and `src/cli/skill/list.rs`. A function
  that only `hidden_input.rs` still used moves there from `terminal.rs`.
- **Dependencies:** none that are new. The tests of `wtctl-platform` use the feature `pty` of `rustix`, as those of wtctl do already.
- **Public interface:** none. Ctrl-C in the list takes 50 milliseconds longer.

## Depends on

None.
