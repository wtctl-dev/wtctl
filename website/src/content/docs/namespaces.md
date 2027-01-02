---
title: Namespaces
description: Several apps in one repo, each with its own variables and databases.
summary: Several apps in one repo
group: Guides
order: 5
search:
  title: Git worktrees in a monorepo with several apps
  description: Run every app of a monorepo in each git worktree, each with its own port, variables and database, and let one app find the port of another.
---

A **namespace** is one app in your repo, with its own variables, databases and containers. With this guide, a repo with
an API and a website gets both of them in every worktree, and the website of a worktree talks to the API of the same
worktree.

If your repo has a single app, there is nothing to do. It has one namespace, called `root`, which is the line
`namespace: root` that `wtctl init` wrote.

## Give each app its config

The config at the root lists the folders of your apps:

```yaml title="wtctl.yaml"
project: w8n3r6ty
base_branch: main
include:
  - apps/api
  - apps/web
```

Keep the `project` that `wtctl init` made for you. If there is no app at the root itself, delete the line `namespace:
root`.

Each app then has a `wtctl.yaml` in its own folder, which starts with its name:

```yaml title="apps/api/wtctl.yaml"
namespace: api
resources:
  dev:
    kind: postgres
variables:
  PORT:
    generate: port
  DATABASE_URL: ${resource.dev.URL}
```

```yaml title="apps/web/wtctl.yaml"
namespace: web
variables:
  PORT:
    generate: port
    range: web
  API_URL: http://localhost:${api.PORT}
```

Both apps have a `PORT`, and each gets a number of its own. No app sees the variables of another one.

A name holds lower-case letters, digits and hyphens. It does not have to be that of the folder. A few names are taken,
such as `shell` and `vault`, and `wtctl validate` tells you when you use one.

## Let one app use the values of another

Put the name of the app in front. In the example above, `${api.PORT}` is the port of the API, so `API_URL` leads to the
right one in every worktree.

This also works for databases. With `DATABASE_URL: ${api.resource.dev.URL}` among its variables, the website uses the
database of the API.

## Share the services of one Compose file

If several apps use the same Postgres server, such as a shop and its back office, put your [Compose
file](/docs/docker-compose/) at the root, and name it in the config there. That config then needs `namespace: root`, also
when there is no app at the root:

```yaml title="wtctl.yaml"
project: w8n3r6ty
base_branch: main
namespace: root
include:
  - apps/shop
  - apps/office
resources:
  stack:
    kind: compose
    file: compose.yaml
    ports:
      db: { service: db, port: 5432 }
```

An app gets databases of its own on that server. The address starts with `root`, because the server belongs to the config
at the root:

```yaml title="apps/shop/wtctl.yaml"
namespace: shop
resources:
  dev:
    kind: postgres
    server:
      host: localhost
      port: ${root.resource.stack.ports.db}
      user: postgres
      password: dev
variables:
  PORT:
    generate: port
  DATABASE_URL: ${resource.dev.URL}
```

```yaml title="apps/office/wtctl.yaml"
namespace: office
resources:
  dev:
    kind: postgres
    server:
      host: localhost
      port: ${root.resource.stack.ports.db}
      user: postgres
      password: dev
variables:
  PORT:
    generate: port
  DATABASE_URL: ${resource.dev.URL}
```

The password is the one in your Compose file. Every worktree then starts one server, with a database for each app.

The config at the root has no variables here. So name the app in every command, also at the root of the repo.

## Run an app

Commit the configs on your base branch, and attach a worktree. This sets up all apps at once:

```console
$ wtctl attach
```

To run something, name the app. This chooses the variables, and not the folder, so go there first:

```console
$ cd apps/web
$ wtctl exec --namespace web npm run dev
```

> **The folder does not choose the app**
>
> Without `--namespace`, wtctl stops in `apps/web` and tells you which names to choose from. If there is an app at the
> root, `--namespace root` takes that one.
>
> An app that you add on a branch counts once its config is on the base branch, or when you [attach with the config of
> your branch](/docs/how-it-works/#the-config-on-the-base-branch-counts). Until then, its folder is part of the app at the root.

`wtctl env`, `wtctl shell` and `wtctl rotate` take `--namespace` too. You can add `--variant`, as in `wtctl exec
--namespace api --variant test npm test`.

## What else belongs to an app

Each app can have every setting under [The app](/docs/config-file/#the-app). Paths in its config start at its own
folder:

- **Env files:** `env_files` in `apps/web/wtctl.yaml` writes `apps/web/.env`.
- **Tests:** each app has [variants](/docs/tests/) of its own.
- **Hooks:** the steps of an app are in its folder, such as `apps/api/.wtctl/hooks`. A step that calls `wtctl exec` has
  to [name the app](/docs/hooks/#tests-and-several-apps) too.
- **Caches:** `copy` in `apps/web/wtctl.yaml` starts at `apps/web`.

## Everything in one file

If you prefer a single config, write all apps under `namespaces` in the one at the root, each with its folder as `path`.
This does the same as the three files of the first example:

```yaml title="wtctl.yaml"
project: w8n3r6ty
base_branch: main
namespaces:
  api:
    path: apps/api
    resources:
      dev:
        kind: postgres
    variables:
      PORT:
        generate: port
      DATABASE_URL: ${resource.dev.URL}
  web:
    path: apps/web
    variables:
      PORT:
        generate: port
        range: web
      API_URL: http://localhost:${api.PORT}
```

Use one way or the other. wtctl does not accept `namespaces` together with `include` or `namespace`.
