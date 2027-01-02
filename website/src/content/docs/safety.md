---
title: Safety
description: What wtctl protects, what it cannot protect, and what you can do about it.
summary: What wtctl can and cannot protect
group: Reference
order: 3
search:
  title: 'Safety: secrets, hooks and your data'
  description: 'What wtctl protects and what it cannot: secrets that coding agents can read, hooks that run without asking, env files and shared Postgres servers.'
---

## What wtctl protects

- **It removes only what it created.** Your own databases, containers and worktrees stay. The one exception is an env
  file that your config names, which it [replaces](#an-env-file-is-replaced-as-a-whole).
- **It leaves your text alone.** `wtctl init` adds a marked block to `AGENTS.md`, and to a `CLAUDE.md` that needs it.
  The rest of the file stays as it is.
- **It asks before it deletes data.** `wtctl detach` and `wtctl cleanup` list what goes first. `wtctl attach` does not
  ask when a changed config means that a database or a container is removed or created again, but it says so.
- **It never deletes your work.** A worktree from `wtctl lease` with changes that you have not committed is not handed
  out again.
- **Secrets stay out of git.** The config only holds their names. The server stores the values encrypted, in a folder of
  your user. The key is a file beside them that only your user can read.

wtctl is made for development on your own machine. Do not keep the secrets of a live system in it.

## Agents can read secrets

wtctl keeps secrets away from other users and from other environments. It does not hide them from a coding agent that
works in the worktree, or from any other program that you run. `wtctl env` prints them.

**What you can do:** use keys for testing, with as few rights as possible. With `wtctl vault set --environment`, a
worktree gets a key of its own.

## Hooks run without asking

Hooks are scripts in the repo. `wtctl attach`, `wtctl lease` and `wtctl detach` run them with your rights, and do not
ask. In a repo that you do not know, that runs the code of somebody else. An agent that may edit a hook can run code
outside its own limits.

**What you can do:** in an unfamiliar repo, run `wtctl validate` before you attach. It lists every script that would
run, and runs none. Or use `--no-hooks`. Each app can have a `.wtctl/hooks` in its own folder. Review changes there as
you review code.

## Hooks can run more than once

When a step fails, the next `wtctl attach` starts again with the first one. When one database is created again, all
steps of the app run, also those for its other databases. A step that empties a table first can delete work that way.

**What you can do:** write every step so that it [does no harm the second
time](/docs/hooks/#make-every-step-safe-to-run-twice).

## What a hook made can stay behind

wtctl does not know what your scripts create, such as a storage bucket. `wtctl cleanup` runs no hooks, because the
worktree is gone, and `--no-hooks` skips them.

**What you can do:** run `wtctl detach` before you delete a worktree. Otherwise, remove these things by hand.

## An env file is replaced as a whole

When your config names a `.env`, the next `wtctl attach` replaces the one that you wrote, in every checkout where you
run it. Git has no copy of it.

**What you can do:** move the values that you need into the config, or into the vault with `wtctl vault set`, before you
add `env_files`.

## An env file holds secrets as plain text

Only your user can read it, but it stays in the worktree after `wtctl detach`. If git does not ignore it, it can be
committed.

**What you can do:** add it to `.gitignore`. If your tools do not need the file, leave `env_files` out and use `wtctl
exec`.

## An app can reach every database on the server

The database user that wtctl creates is a superuser, because many frameworks create databases and install extensions.
Your app only gets the address of its own database. But with that user, it could change or delete every other one on the
same Postgres server.

**What you can do:** use a server that holds nothing but development data.

## Copied files can be wrong or large

With `copy`, wtctl copies folders such as `node_modules` into new worktrees. Two things can go wrong:

- **Some caches hold absolute paths**, such as `.venv` of Python. The copy still points at the main checkout. Do not
  list them, and create them in each worktree.
- **A copy can take all of its size again.** On macOS, and on Linux with Btrfs or XFS, it takes almost no space at
  first. On ext4, which most Linux systems use, it takes all of it.

## Report a problem

To report a security problem in private, follow [SECURITY.md](https://github.com/wtctl-dev/wtctl/blob/main/SECURITY.md).
