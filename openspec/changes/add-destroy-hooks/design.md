# Design

## Context

`add-create-hooks` finds and runs the steps of a hook. `detach` today asks, removes the resources and the environment, lets go of the
branch in a worktree of the pool, and removes `.wtctl/local` last. It never reads the config.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Nothing is destroyed that a failed step may still need.
- No script can trap an environment.

**Non-Goals:**

- Undoing the steps of a create hook. wtctl does not know what they did.

## Decisions

### 1. The order in `detach`

1. Find the environment, read the config, find the steps of both hooks and their mistakes.
2. Ask.
3. Run `before-destroy`.
4. Remove the resources and the environment.
5. Run `after-destroy`.
6. Look for unfinished work, let go of the branch, and remove `.wtctl/local`.

Everything that can fail without a change comes before the question. The steps of both hooks are found in the first step, so that a
mistake in `after-destroy` does not show only when the environment is gone.

Before the question, `detach` also looks for unfinished work, as today, because the question names it. The answer after the steps is the one that
counts.

### 2. No variables of the app at the end

wtctl could work the variables out before the removal and keep them for `after-destroy`. The address of a database would then lead nowhere, and
a port could belong to another worktree already. A script that stops whatever listens on `$PORT` would stop the app of somebody else.

What stays true is the worktree, the main checkout, the branch and the ID of the environment. The worktree still has its branch at that moment, because
letting go of it comes after.

`wtctl exec` cannot run such a step by hand, because there is no environment. It can be started directly, with the variables set by hand.

### 3. Without a config

The namespaces, and with them the folders that can have hooks, come from the config. When it cannot be used, there are two bad ways: to pass over
the hooks without a word, or to refuse in projects that have none. So git is asked for files in the destroy folders of any `.wtctl/hooks`,
also those that are not tracked. This was tried with a glob pattern of `git ls-files` in a test repository. Only when there is one, `detach` fails.

*Alternative:* going on with a warning. The step would never run, because the environment is gone afterwards.

### 4. Failures

A failure at `before-destroy` leaves an environment that is as good as before, apart from what the steps did. The person or the agent corrects the
script or passes `--no-hooks`.

At `after-destroy`, there is nothing to go back to. `detach` goes on, so that the worktree is not left half attached.

When `detach` is killed after the environment was removed, the next one finds a worktree that is not attached, and runs no step. Running `after-destroy`
there would also run it in a worktree whose server has lost its database.

### 5. Platforms

There is nothing here that differs between Linux and macOS, beyond what `add-create-hooks` names.

### 6. Tests

`tests/hooks.rs` covers both hooks through the binary, with scripts that write down what they got and what was there. `tests/leasing.rs` covers the pool, and
`tests/compose.rs`, which needs Docker, a container that has stopped before `after-destroy`.

## Risks / Trade-offs

- [An agent passes `--no-hooks` as soon as a step fails, and something stays behind] → The message names the step and its failure first, and
  `add-hook-guidance` tells the agent to look at the cause.
- [`detach` takes long] → Each step is named as it starts.
- [A folder that a container has written belongs to another user, so the step cannot delete it] → This is a matter of the script. The failure is a warning
  that names it.
