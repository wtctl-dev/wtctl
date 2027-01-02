---
title: Databases
description: A Postgres database of its own for each worktree.
summary: A database for each worktree
group: Guides
order: 1
search:
  title: A Postgres database for each git worktree
  description: Give each git worktree its own Postgres database, so that branches and coding agents run migrations and tests without touching the same data.
---

With this guide, every worktree gets its own database on the Postgres server that you already run. Two agents can run
migrations and tests at the same time, and neither sees the data of the other.

You need `psql`, and a Postgres server of version 13 or newer. It can run on your machine or in a container. Your user
there has to be a superuser.

## Add a database

```yaml title="wtctl.yaml"
resources:
  dev:
    kind: postgres
variables:
  DATABASE_URL: ${resource.dev.URL}
```

`dev` is a name of your choice. Your app has to take the address of its database from the variable, here `DATABASE_URL`.
If it wants the parts one by one, use `${resource.dev.HOST}`, `PORT`, `NAME`, `USER` and `PASSWORD` in the same way.

Commit the change on your base branch. Then attach a worktree, and look into its new database:

```console
$ wtctl attach
$ wtctl exec sh -c 'psql "$DATABASE_URL"'
```

## Name the server

Without more settings, wtctl uses the server that `psql` reaches in your shell. To name another one, add `server`.

> **Do this before you fill the database**
>
> When you change the settings of a database that is there already, the next `wtctl attach` creates it again, without
> its data. If the server is a service of a [Compose resource](/docs/docker-compose/#before-you-change-the-resource) of
> wtctl, a change there does the same.

```yaml title="wtctl.yaml"
resources:
  dev:
    kind: postgres
    server:
      host: localhost
      port: 5433
      user: postgres
      password: ${vault.PG_PASSWORD}
```

The config is committed, so the password belongs in the vault. This asks for it, and shows nothing of what you type:

```console
$ wtctl vault set PG_PASSWORD
```

> **Use a server for development only**
>
> The user that wtctl creates for your app is a superuser, because many frameworks need that. Your app could change
> every other database on the same server. [More about
> this](/docs/safety/#an-app-can-reach-every-database-on-the-server)

## Fill it

A new database is empty. Run your migrations through wtctl, so that they reach the right one:

```console
$ wtctl exec npm run migrate
```

A [hook](/docs/hooks/) does this for you in every new worktree.

## A new password

`wtctl rotate` replaces the password of the database, and every other value that wtctl made up. The data stays.

## Remove it

> **This deletes the data**
>
> `wtctl detach` deletes the databases of the worktree. So does `wtctl attach` when you remove a database from the
> config, or change its settings or those of the Compose resource that it is in.

```console
$ wtctl detach
```

wtctl never deletes a database that your app created itself, such as a second one for its tests. Better give the tests
[a database from wtctl](/docs/tests/).
