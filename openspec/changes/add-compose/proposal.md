# Proposal

## Why

Many projects describe their databases, caches and brokers in a Compose file. Two worktrees that start it
clash: they want the same ports, and often the same names. This change gives each environment its own copy
of what the file describes, without a change to the file.

This change belongs to phase 3.

## What Changes

- The kind `compose`. It names a Compose file, and each environment gets a Compose project of its own from it.
- `ports` gives a name to each port that an app needs. wtctl picks the port on the host. Every other port that
  the file publishes is left unpublished.
- `services` starts only some services. Without it, those start that `docker compose up` would start.
- `environment` hands values of wtctl to the Compose file, besides those of the shell and of the `.env`
  beside the file.
- The containers run in the background. `wtctl attach` returns when they run, or are healthy where they have a
  health check. A later `attach` starts them again when they have stopped, applies what changed in the
  Compose file, and keeps the volumes.
- The outputs `ports.<name>` and `PROJECT`. With `PROJECT` in the variable `COMPOSE_PROJECT_NAME`,
  `wtctl exec docker compose logs` shows the logs of this worktree.
- `wtctl detach` and `wtctl cleanup` remove the containers, networks, volumes and built images.

```yaml
resources:
  stack:
    kind: compose
    file: compose.yaml
    ports:
      db: { service: postgres, port: 5432 }
variables:
  COMPOSE_PROJECT_NAME: ${resource.stack.PROJECT}
  DATABASE_URL: postgresql://postgres:postgres@localhost:${resource.stack.ports.db}/app
```

wtctl calls `docker compose`, which has to be installed, in version 2.26.0 or newer.

### Out of scope

- Several Compose files. One file can include others, with Compose's own `include`.
- A kind for a single container (DKR-3). A short Compose file does the same.
- A `postgres` resource on a server that Compose runs: `add-nested-resources`. Until then, an app uses the
  server directly, as in the example.
- Collecting logs, or writing them to files. Docker keeps them.
- Showing the progress while images are pulled.
- An engine on another machine.
- Podman. Docker Compose can use its socket, and nothing here rules it out, but it is not tested.
  `podman-compose` cannot remove a project without its file, and is refused.
- Stopping containers when an environment is idle. This comes in phase 4.

### Requirements delivered

- **DKR-1** and **DKR-2**.
- **DKR-5**, for the CLI.

This change also corrects `docs/prd.md`:

- DKR-1: only the ports that the config names are published.
- DKR-3 moves to "Direction, not yet committed".
- PG-5: the server is one that Compose runs.

### Open questions settled

- How are Docker and Compose configured, and how is a Compose project copied without editing the file? A
  resource of the kind `compose` names the file. wtctl gives Compose a project name and a second file on
  standard input, which replaces ports and fixed names.

## Capabilities

### New Capabilities

- `compose`: a Compose project for each environment: which file and services, how environments are kept apart,
  what an app learns of it, and what is removed.

### Modified Capabilities

- `project-config`: a reference can name an output that has two parts, such as `ports.db`.
- `agent-skill`: what the skill says about containers.

## Impact

- **Code:** the module `compose` in `wtctl-adapters`, and the form of references in `wtctl-config`.
- **Tests:** `tests/compose.rs` with the feature `test-compose`, which needs Docker.
- **Public interface:** the kind, its settings and its outputs.
- **Dependencies:** none are new. `serde_json` reads and writes what Compose gets, apart from two YAML tags.
- **Documents:** `README.md` shows an example and names the limits.

## Depends on

- `copy-before-resources`
- `add-resource-start`
