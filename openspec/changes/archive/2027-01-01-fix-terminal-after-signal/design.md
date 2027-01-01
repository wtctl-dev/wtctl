# Design

## Context

`dialoguer` draws the list. For each key, its library `console` does this on the main thread:

1. It looks up how the terminal is set.
2. It sets it so that a key arrives at once and is not shown.
3. It waits for the key, and sets the terminal back.

`HiddenCursor` in `wtctl-platform` catches the signals that end wtctl. A task on another thread then sets the terminal back, shows the cursor
again, and ends the process. Nothing keeps the two threads apart:

| Main thread | Task for the signal |
| --- | --- |
| 1. looks up how the terminal is set | |
| | sets the terminal back |
| 2. sets it so that keys are not shown | |
| | shows the cursor, and ends the process |

The second fault has the same origin. A signal also interrupts step 3. `console` takes that for Ctrl-C, and sends `SIGINT` to its own process.
Under load, the task can learn of `SIGINT` before it learns of the `SIGTERM` that came first.

How often it happens, with `SIGTERM` as soon as the list is there, and 32 lists at once on 24 processors:

| Of 96,000 runs | Before | With this change |
| --- | --- | --- |
| The terminal does not show what is typed | 218 | 0 |
| wtctl has ended by another signal | 100 | 0 |

With 20 milliseconds between the list and the signal, neither happened in 9,600 runs of the old wtctl. When the steps of the table are held
apart by force, its terminal is wrong every time.

## Goals / Non-Goals

**Goals:**

- The terminal is as it was before, whenever the signal comes.
- wtctl ends by the signal that was sent.

**Non-Goals:**

- Changing how the list looks or which keys it knows.

## Decisions

### 1. The terminal is set back twice

After the signal, the task sets the terminal back, waits for 50 milliseconds, and sets it back again. Then it shows the cursor and ends the
process.

That is enough, because the main thread changes the terminal at most once more, unless more keys arrive. After step 2, it waits for a key. If
it waited already, the signal has interrupted it, and it sets the terminal back itself.

Once the list is closed, nothing changes the terminal any more. A signal that comes then ends the process without the wait.

This is a wait, and not a proof. It fails when the main thread gets no processor for 50 milliseconds, right between steps 1 and 2.

*Alternatives:*

- *A list of our own.* wtctl would set the terminal once, as `wtctl vault set` does, and there would be no gap at all. But it would have to
  draw the list, move in it and read the keys itself. That is a lot of code for something this rare.
- *Stopping the main thread first.* It needs a signal handler of our own, and so `unsafe`, which wtctl forbids.
- *A lock around the change of the terminal.* `console` changes it and waits for the key in one call. The task would wait for that key too.
- *Starting `stty` in place of the process.* That ends all other threads at once. But wtctl would then end with the result of `stty`, and not
  by the signal.

### 2. `SIGINT` gives way to another signal

When the task has caught `SIGINT`, it looks again after the 50 milliseconds. If `SIGTERM` or `SIGHUP` has come as well, it ends the process with
that one. The other way round, nothing changes.

A person who presses Ctrl-C sends only `SIGINT`, so this ends as before.

### 3. A choice after the signal does not count

The task learns of a signal some time after it has arrived, and the return key can close the list in between. In half of 3,200 runs in which
the key followed the signal at once, wtctl installed the skill. So the signal handler itself notes that a signal has arrived, with
`signal_hook::flag`. When the list is closed, wtctl looks at that first, also when the list has failed. It fails when the terminal is closed, and wtctl
would end with that error, and not by `SIGHUP`.

### 4. Only for the list

The second step goes into `HiddenCursor`, and not into what it shares with `HiddenInput`. While that asks for a value, a wait would only give
more time in which an answer still counts after the signal.

### 5. Platforms

It is the same on Linux and macOS. Signals and the settings of a terminal are Unix facilities, and are in `wtctl-platform` already.

### 6. Tests

A test in `wtctl-platform` has a terminal of its own, and changes it in the time between the two steps. That forces the order from the table.
The terminal has to be right in the end.

The other faults cannot be forced through the binary. The test `leaving_the_list_changes_nothing` checks the first two by chance, and the runs
from the table above were made by hand.

## Risks / Trade-offs

- [Keys arrive all the time while the signal comes] → For each key, the main thread changes the terminal again, and can do so between steps 1
  and 2 of the second time as well. With a key every 2 milliseconds, the terminal was wrong in 3 of 2,400 runs, and in 443 before this change.
  With one every 30 milliseconds, as from a key that is held, it was never wrong, and in 961 before.
- [A machine is so busy that 50 milliseconds are not enough] → The terminal is wrong, as today, but far less often.
- [The return key follows the signal within microseconds] → The choice can still count, in up to 4 of 9,600 runs under load. The system can
  give the signal to a thread that does not run yet. Nobody can tell then which of the two came first.
- [It is not certain that this was the fault on the Mac with an Intel processor] → The test says only that the terminal was wrong. If it fails
  there again after this change, the cause is another one.
