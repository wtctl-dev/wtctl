---
title: How it works
description: What an environment is, what the server does, and which config counts.
group: Start here
order: 2
search:
  title: How environments for git worktrees work
  description: 'What wtctl gives each git worktree: ports, databases, containers and variables. How its server keeps them apart, and which config counts.'
---

## Every worktree gets an environment

Git gives each worktree its own files. Everything else still belongs to the whole machine, so two worktrees fight over
the same port and the same database. wtctl gives each worktree an **environment**, which holds what has to differ:

- **Ports** that no other environment on your machine has, in this project or another.
- **Databases** of its own, on the Postgres server that you already run.
- **Containers** of its own, from the Compose file that you already have.
- **Variables** with the values of all these, for your app to read.

`wtctl attach` gives the current worktree an environment, and `wtctl detach` removes it with its data. It does not
matter who created the worktree: you, your coding agent, or wtctl. Your main checkout can have an environment too.

You can run `wtctl attach` as often as you like. When there is nothing to do, it changes nothing. After a change to the
config, it brings the environment up to date.

> **A changed resource starts empty**
>
> When you change the settings of a database or a Compose resource, the next `wtctl attach` creates it again without its
> data. The same happens to a database on a server in that Compose resource. A resource that is no longer in the config
> is removed. It tells you when it does so.

An environment stays with its worktree when you rename the folder. A copy of the folder does not get the same one:
there, `wtctl attach` stops, and `wtctl attach --override` gives the copy an environment of its own.

## Your app reads its values from variables

wtctl never starts your app or watches it. You start it as always, and wtctl hands it the variables:

```console
$ wtctl exec npm run dev
```

For a tool that you start without `wtctl exec`, wtctl can also write the variables into a file such as `.env`. A value
that wtctl made up, such as a port, stays the same until you replace it with `wtctl rotate`.

## Each app is a namespace

Variables, databases and containers belong to an app, which wtctl calls a **namespace**. A repo with one app has one
namespace, called `root`. In a repo with several, each has its own name and folder, and an environment holds all of
them. One app can use the values of another, such as its port. [More about namespaces](/docs/namespaces/)

## The server remembers, and the command does the work

The server is one small program in the background that belongs to you. It keeps the list of environments, ports and
names, so that no two are the same. It also keeps your secrets, encrypted. It answers only programs of your own user,
and nothing on the network.

The commands do the rest in your own shell: they create databases, start containers and run your scripts. They never
start the server for you. When it is not running, a command says so, and you run `wtctl server start`. The script
that [upgrades wtctl](/docs/upgrade/#upgrade) starts a running server again.

**wtctl removes nothing on its own.** When you delete a worktree that still has an environment, its database stays,
because the server cannot tell a deleted folder from one that you moved. `wtctl status --all` lists what is left over,
and `wtctl cleanup` removes it.

## The config on the base branch counts

Every worktree follows the `wtctl.yaml` that is **committed on the base branch**, which is mostly `main`. This way they
all have the same setup, also on branches that are older than the config. It has two consequences:

- A change on your branch does nothing until it is merged.
- wtctl reads your local `main`, and never fetches. Pull to get the changes of others.

While no config is committed on the base branch, wtctl uses the one in the current worktree. Other worktrees cannot see
that one.

To try a changed config in one worktree, attach with it. The second command goes back:

```console
$ wtctl attach --config wtctl.yaml
$ wtctl attach --default-config
```

Your scripts in `.wtctl/hooks` are different: each worktree runs those of its own branch.
