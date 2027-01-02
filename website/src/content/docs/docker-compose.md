---
title: Docker Compose
description: A separate copy of the services in your Compose file for each worktree.
summary: A separate copy of your services
group: Guides
order: 2
search:
  title: Docker Compose with git worktrees
  description: Run a separate copy of your Docker Compose services in each git worktree, with its own ports, volumes and networks, and no port conflicts.
---

With this guide, every worktree gets its own copy of the databases, caches and brokers in your Compose file. The file
itself stays as it is. wtctl gives each copy its own host ports, and its own names for containers, networks and volumes.

You need Docker with Compose 2.26.0 or newer.

## Add your Compose file

```yaml title="wtctl.yaml"
resources:
  stack:
    kind: compose
    file: compose.yaml
    services:
      - postgres
      - redis
    ports:
      db:
        service: postgres
        port: 5432
      cache:
        service: redis
        port: 6379
variables:
  COMPOSE_PROJECT_NAME: ${resource.stack.PROJECT}
  DB_PORT: ${resource.stack.ports.db}
  DATABASE_URL: postgresql://postgres:dev@localhost:${DB_PORT}/shop
  REDIS_URL: redis://localhost:${resource.stack.ports.cache}
```

- **`ports`** gives a name to each port that your app needs. wtctl picks a free port of your machine for it. A port that
  you do not name here is not published, whatever the Compose file says.
- **`services`** says what to start, with everything that those depend on. Leave out your app itself.

Commit the change on your base branch, and attach a worktree:

```console
$ wtctl attach
$ wtctl exec npm run dev
```

`wtctl attach` waits until the services are ready. It can only know that if they have a health check. Of a service
without one, it only checks that it still runs after two seconds.

## Look into the containers

`COMPOSE_PROJECT_NAME` lets `docker compose` find the containers of this worktree:

```console
$ wtctl exec docker compose ps
$ wtctl exec docker compose logs postgres
```

Use `docker compose` only to look, as with `ps`, `logs` and `exec`. Start and stop with wtctl instead. `docker compose
up` would take the ports in the file, and `down --volumes` can delete a volume of yours.

## Before you change the resource

> **Some changes delete the data**
>
> The next `wtctl attach` creates the services again, with empty volumes, when you change one of these in `wtctl.yaml`:
> `file`, `ports`, `services`, a name under `environment`, or what a value there refers to, such as `${vault.API_KEY}`.
>
> A `postgres` resource on one of these services is created again with it, and is empty too.

A worktree that you attach for the first time has nothing to lose. In the others, save what you need before you attach
again.

## Pass values to the Compose file

If your Compose file uses variables such as `${POSTGRES_PASSWORD}`, set them with `environment`:

```yaml title="wtctl.yaml"
resources:
  stack:
    kind: compose
    file: compose.yaml
    environment:
      POSTGRES_PASSWORD: dev
      API_KEY: ${vault.API_KEY}
```

Store the value that comes from the vault, and attach again:

```console
$ wtctl vault set API_KEY
$ wtctl attach
```

A fixed password is fine for a database here. It belongs to one worktree, and only your machine can reach it.

## After a change

When you change the Compose file, or when the containers have stopped, such as after a restart of your machine, run
`wtctl attach` again. The volumes keep their data.

A change in `wtctl.yaml` is different: it can [empty the volumes](#before-you-change-the-resource).

## Stop what you do not need right now

The containers of every worktree take memory, even if you have not touched it for days. Suspending stops them, and keeps
their data and their ports:

```console
$ wtctl suspend
$ wtctl suspend login-page
$ wtctl suspend --others
```

The first one is for the current worktree, the second for the worktree on the branch `login-page`, and the third for
every worktree but the current one. `wtctl status --all` shows which are suspended.

The next `wtctl attach` or `wtctl exec` starts them again. If you start your app without `wtctl exec`, run `wtctl
attach` first.

- An app that is still running loses its database, also in the worktrees that `--others` reaches. wtctl never suspends
  anything on its own.
- Use `restart: unless-stopped` in your Compose file, and not `always`. With `always`, Docker starts suspended
  containers again when it starts itself.

## Remove them

> **This deletes the data**
>
> `wtctl detach` removes the containers of the worktree with their volumes.

```console
$ wtctl detach
```

## What can still clash

wtctl does not change these, so two worktrees can still get in the way of each other:

- a fixed subnet in the Compose file
- a service with `network_mode: host`
- a folder that is mounted by an absolute path

## Several Compose files

wtctl reads only the file that you name, and no `compose.override.yaml`. If you need both, write a file that includes
them:

```yaml title="compose.wtctl.yaml"
include:
  - path:
      - compose.yaml
      - compose.override.yaml
```

Then name it in place of the first one. This [empties the volumes](#before-you-change-the-resource) of worktrees that
are attached already:

```yaml title="wtctl.yaml"
resources:
  stack:
    kind: compose
    file: compose.wtctl.yaml
```
