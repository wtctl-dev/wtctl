---
title: Env files
description: A .env with the right values in each worktree, and a safe place for your secrets.
summary: A .env for tools that need one
group: Guides
order: 3
search:
  title: A .env file for each git worktree
  description: Write a .env with the right ports and database into each git worktree, and keep API keys in an encrypted vault instead of in git.
---

`wtctl exec` hands your app its variables, and many projects need nothing else. Some tools only read a file such as
`.env`, though, or you start them without wtctl. With this guide, wtctl writes that file in every worktree.

## Save your own values first

> **wtctl replaces the whole file**
>
> The next `wtctl attach` writes a new `.env` in place of yours, in every checkout where you run it. Git has no copy of
> the old one. Move the values that you still need before you go on.

There are three places for a value of your old `.env`:

- **It is the same for everybody**, such as a log level: write it into `variables`.
- **It has to differ in each worktree**, such as a port or a database: let wtctl make it.
- **It is a secret**, such as an API key: put it in the vault.

## Put secrets in the vault

The vault keeps secrets on your machine, encrypted. The config only names them, so it is safe to commit. Store one like
this. wtctl asks for the value, and shows nothing of what you type:

```console
$ wtctl vault set STRIPE_KEY
```

Every worktree of the project then gets it. To give the current worktree another one, add `--environment`.

## Name the file

Now add the file and the variables to the config:

```yaml title="wtctl.yaml"
env_files:
  - .env
variables:
  LOG_LEVEL: debug
  PORT:
    generate: port
    range: web
  APP_URL: http://localhost:${PORT}
  STRIPE_KEY: ${vault.STRIPE_KEY}
```

The file holds secrets, so add it to `.gitignore`. Then commit the config on your base branch, and attach:

```console
$ wtctl attach
```

## Change a value later

Do not edit `.env` yourself, because wtctl writes over it. Change the config or the vault, and run `wtctl attach` again.

When somebody else uses the project for the first time, their vault is empty. `wtctl attach` names what is missing, and
this asks for each of them:

```console
$ wtctl vault set
```

## Good to know

- The path starts at the folder of the app. You can name several files.
- `.env` stays in the worktree after `wtctl detach`. Delete it if you do not want to keep the secrets there.
- Tools do not all read an env file in the same way. A value that some of them would misread, such as one with both
  kinds of quotes, is left out, and wtctl warns you.
- Your tests can have [a file of their own](/docs/tests/).
