---
title: Config file
description: Every setting of wtctl.yaml, with examples.
group: Reference
order: 2
search:
  title: 'wtctl.yaml: every setting, with examples'
  description: 'The reference of wtctl.yaml: variables, generated ports, Postgres and Docker Compose resources, env files, variants, and several apps in one repo.'
---

`wtctl.yaml` is at the root of your repo. `wtctl init` creates it, and you commit it. The one on the [base
branch](/docs/how-it-works/#the-config-on-the-base-branch-counts) counts in every worktree.

`wtctl schema` describes every setting of the version that you have installed. After each change, run `wtctl validate`,
which prints every problem with its line.

## A complete example

An app with a port, a secret, and a database of its own for the tests:

```yaml title="wtctl.yaml"
project: w8n3r6ty
base_branch: main
namespace: root
env_files:
  - .env
copy:
  - node_modules/
resources:
  dev:
    kind: postgres
  test:
    kind: postgres
variables:
  PORT:
    generate: port
    range: web
  APP_URL: http://localhost:${PORT}
  DATABASE_URL: ${resource.dev.URL}
  STRIPE_KEY: ${vault.STRIPE_KEY}
variants:
  test:
    variables:
      DATABASE_URL: ${resource.test.URL}
```

## The project

These settings belong only in the config at the root.

### `project`

The ID of your project, which `wtctl init` makes up. Every clone and worktree shares it. Do not change it.

### `base_branch`

The branch whose config counts, and from which `wtctl lease` starts new branches. The default is the default branch of
`origin`, or `main` when git knows none.

### `worktree_folder`

The folder in which `wtctl lease` creates worktrees. The path starts at the main checkout, and may lead out of it. The
default is `.wtctl/local/worktrees`, which git ignores. If you choose another folder inside the repo, add it to
`.gitignore`.

```yaml
worktree_folder: ../shop-worktrees
```

## The app

### `namespace`

The name of the app that the settings below belong to. The app at the root of the repo is called `root`. Lower-case
letters, digits and hyphens are allowed. [More about namespaces](/docs/namespaces/)

### `variables`

The variables that your app reads. A value is a text, or something for wtctl to make up:

```yaml
variables:
  LOG_LEVEL: debug
  PORT:
    generate: port
    range: web
  SESSION_KEY:
    generate: text
    length: 64
    secret: true
  APP_URL: http://localhost:${PORT}
```

`generate: port` is a free port that no other environment has. `range` says what it is for, `web` or `database`, so that
you recognise it by its number. Leave it out for anything else.

`generate: text` is a random text of lower-case letters and digits. `length` goes from 1 to 1024, and is 32 without it.
With `secret: true`, wtctl stores it encrypted.

A text can hold references:

| Reference | Value |
| --- | --- |
| `${PORT}` | Another variable of the app |
| `${resource.dev.URL}` | Something that a resource gives |
| `${vault.STRIPE_KEY}` | A secret that you stored with `wtctl vault set` |
| `${shell.HOME}` | A variable of the shell that you run wtctl in |
| `${environment.id}` | The ID of the environment, which differs in each worktree |
| `${web.PORT}` | A variable of the app `web` |
| `${web.test.PORT}` | The same, in its variant `test` |
| `${web.resource.dev.URL}` | Something that a resource of the app `web` gives |

To write the characters `${` themselves, double the dollar sign: `$${`.

### `env_files`

Files such as `.env` that `wtctl attach` and `wtctl rotate` write all variables into. The paths start at the folder of
the app. Without this setting, wtctl writes none.

**They replace the whole file, also one that you wrote.** Move what you need into `variables` or the vault first, and
add the file to `.gitignore`. [More about env files](/docs/env-files/)

### `variants`

Other values for the same variables, such as for tests. A variant lists only what differs. It can have `variables` and
`env_files` of its own, and you use it with `wtctl exec --variant test`.

```yaml
variables:
  PORT:
    generate: port
  LOG_LEVEL: debug
variants:
  test:
    env_files:
      - .env.test
    variables:
      PORT:
        generate: port
      LOG_LEVEL: warn
```

A generated value is shared, unless the variant has a generator too. Without its own `PORT`, the tests here would use
the port of the app. [More about tests](/docs/tests/)

### `resources`

The databases and containers that each environment gets, by a name of your choice. `kind` says which it is.

**When you change the settings of a resource, the next `wtctl attach` creates it again, without its data.** A database
on a service of a Compose resource goes with that resource. A resource that you remove from the config is deleted.

### `copy`

Files that git ignores and your app needs, such as `node_modules/`. `wtctl attach` copies them from the main checkout
into a worktree that does not have them yet. The patterns are written as in `.gitignore`. wtctl also copies what a
`.worktreeinclude` file at the root of the repo lists.

```yaml
copy:
  - node_modules/
  - .env.local
```

Leave out caches that hold absolute paths, such as `.venv` of Python.

## Postgres

`kind: postgres` creates a database on a Postgres server that already runs, with a user of its own.

```yaml
resources:
  dev:
    kind: postgres
    server:
      host: localhost
      port: 5433
      user: postgres
      password: ${vault.PG_PASSWORD}
variables:
  DATABASE_URL: ${resource.dev.URL}
```

### `server`

Where the server is: `host`, `port`, `user` and `password`. What you leave out is as `psql` has it in your shell. The
user has to be a superuser, and the server Postgres 13 or newer.

The database gives you `URL`, `HOST`, `PORT`, `NAME`, `USER` and `PASSWORD`, as in `${resource.dev.HOST}`. [More about
databases](/docs/databases/)

## Compose

`kind: compose` starts a copy of the services in your Compose file for each worktree.

```yaml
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
    environment:
      API_KEY: ${vault.API_KEY}
variables:
  DB_PORT: ${resource.stack.ports.db}
  DATABASE_URL: postgresql://postgres@localhost:${DB_PORT}/app
  REDIS_URL: redis://localhost:${resource.stack.ports.cache}
```

### `file`

The path of the Compose file, which starts at the folder of the app. It is needed. wtctl reads only this one, and no
`compose.override.yaml`.

### `ports`

The ports that your app needs, by a name of your choice. `service` is the name in the Compose file, and `port` the one
inside the container. wtctl picks the port of your machine, which `${resource.stack.ports.db}` gives you. A port that
you do not list is not published.

### `services`

The services to start, with those that they depend on. Without it, all of them start. Leave out your app itself.

### `environment`

Values for the variables that the Compose file uses, such as `${API_KEY}`. They count more than those of your shell.
[More about Docker Compose](/docs/docker-compose/)

## Several apps in one repo

Each app is a [namespace](/docs/namespaces/), with a name, a folder, and variables and resources of its own. There are
two ways to write this. The first is one file with `namespaces`:

```yaml title="wtctl.yaml"
project: w8n3r6ty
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

### `namespaces`

The apps by name. Each has a `path`, its folder from the root of the repo, and can have every setting under [The
app](#the-app). It takes the place of `namespace`.

### `include`

The second way is a config in the folder of each app. The one at the root lists the folders:

```yaml title="wtctl.yaml"
project: w8n3r6ty
include:
  - apps/api
  - apps/web
```

```yaml title="apps/api/wtctl.yaml"
namespace: api
variables:
  PORT:
    generate: port
```

```yaml title="apps/web/wtctl.yaml"
namespace: web
variables:
  PORT:
    generate: port
    range: web
  API_URL: http://localhost:${api.PORT}
```

If there is an app at the root too, describe it in the config there, with `namespace: root`.

Either way, name the app when you run something. That chooses the variables, and not the folder, so go there first:

```console
$ cd apps/web
$ wtctl exec --namespace web npm run dev
```

## Your own settings

Two settings belong to you and not to the project. They are in `~/.config/wtctl/settings.yaml`, which you create
yourself:

```yaml title="~/.config/wtctl/settings.yaml"
pool:
  max_size: 5
version_check: false
```

- `max_size` is how many worktrees `wtctl lease` may create in each repo. [More about reusing
  worktrees](/docs/reuse-worktrees/#set-a-maximum)
- `version_check: false` keeps wtctl from [looking for a newer version](/docs/upgrade/#see-whether-there-is-a-newer-version).

If `XDG_CONFIG_HOME` is set, the file is `wtctl/settings.yaml` in that folder. When you set the variable later, and the
server starts at login, run `wtctl server auto-start on` again, so that the server finds the file too.
