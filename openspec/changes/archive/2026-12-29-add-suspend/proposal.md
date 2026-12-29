# Proposal

## Why

The containers of an environment run until `wtctl detach` removes them with their data. With several worktrees, most
of them wait for somebody while their databases use memory. `wtctl suspend` stops the containers and keeps everything
else, and the next command that needs them starts them again.

This change belongs to phase 4. Only a person suspends an environment, or an agent that was asked to. The server never does,
because nothing tells it reliably whether somebody still needs one.

## What Changes

```sh
wtctl suspend            # stops the containers of this worktree; the data and the ports stay
wtctl exec npm test      # starts them again first, and then runs the tests

wtctl suspend search     # the same for the worktree with the branch `search`
wtctl suspend --others   # the same for every worktree but this one
```

- `wtctl suspend` stops the containers of the current worktree's environment. It asks no question, because nothing is
  lost.
- With a branch, it does so in the worktree that has it checked out. With `--others`, it does so in all other worktrees of
  the repository.
- `wtctl attach`, `exec`, `shell` and `rotate` start them again. So does `wtctl detach` when there are `before-destroy`
  steps, which can need a database.
- `wtctl env` and `wtctl status` start nothing. `env` warns that the environment is suspended.
- `wtctl status`, `wtctl status --all` and `wtctl server environments` say which environments are suspended, and since
  when.
- `wtctl status --all` also shows when wtctl was last used in each worktree. It is a hint for whoever decides what to
  suspend, and nothing acts on it.
- `exec`, `shell`, `rotate` and `detach` start the containers as they were. Only `attach` applies a change of the config
  or of the Compose file.
- `wtctl suspend` fails in a step of a hook, and while `detach` works in the worktree.
- Commands that start, stop or remove the resources of one environment wait for each other.
- An adapter gets the operations `stop` and `resume`. For `postgres`, there is nothing to stop, because wtctl does not run that
  server.
- The agent skill says what a suspended environment is.

### Out of scope

- Suspending without being asked. See the design.
- Suspending an environment by its ID, or one whose worktree is gone. `wtctl cleanup` removes that one.
- Suspending in all projects of the machine at once.
- Stopping programs that somebody runs in the worktree, such as a dev server.
- Starting containers when an app is started without wtctl. `wtctl attach` does it then.

### Requirements delivered

- **IDL-4** and **CLI-7**.
- **IDL-8**, for suspending and resuming.
- **DKR-5**, for the part that containers are stopped.

This change also corrects `docs/prd.md`: RES-2 gets the operations. IDL-4, CLI-7 and DKR-5 were corrected with the plan of
phase 4.

### Open questions settled

None of those in `docs/prd.md`. These answers were agreed in review:

- The server does not suspend idle environments.
- `env` does not resume. Tools such as direnv run it whenever somebody enters the folder, which would start containers
  for a look around.
- `exec` resumes whatever the program needs. wtctl cannot tell whether it needs a container.

## Capabilities

### New Capabilities

- `suspending`: stopping what an environment runs, starting it again, and what the commands say about it.

### Modified Capabilities

- `compose`: what suspending stops and keeps, what resuming starts, and that services without data are created again.
- `resources`: no warning about a resource that goes with the one it is inside of.
- `variables`: a warning of `env` that is not about a variable.
- `environments`: the last use in `wtctl status --all`.
- `agent-skill`: what the skill says about a suspended environment.

## Impact

- **Code:** the trait `Adapter` with the `compose` adapter, the orchestrator, a lock for each environment in
  `wtctl-platform`, the commands named above, and three requests of the private protocol.
- **Registry:** the layout gets one more step.
- **Public interface:** the command `suspend`, the field `suspended` in the JSON of `status`, `status --all` and
  `server environments`, and the field `last_used` in that of `status --all`.
- **Dependencies:** none are new.

## Depends on

None
