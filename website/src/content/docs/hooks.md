---
title: Hooks
description: Your own scripts, which migrate and seed every new worktree.
summary: Migrate and seed new worktrees
group: Guides
order: 6
search:
  title: Migrate and seed the database of each worktree
  description: 'Run your own scripts when a git worktree gets its environment: install dependencies, migrate and seed the database, or restore a dump.'
---

A new environment has empty databases. With this guide, `wtctl attach` also runs your migrations and adds some data, so
that every new worktree is ready to use.

## Write a step

Hooks are scripts in your repo, in `.wtctl/hooks`. `wtctl init` has created a folder there for each hook. `after-create`
runs when the databases and containers are ready:

```sh title=".wtctl/hooks/after-create/10-migrate.sh"
#!/bin/sh
set -eu
npm run migrate
```

Each file is a **step**. Its name starts with two digits and a hyphen, and the steps run in the order of their names. It
can be in any language, as long as the first line names the program that runs it. It also has to be executable:

```console
$ chmod +x .wtctl/hooks/after-create/10-migrate.sh
$ wtctl validate
```

`wtctl validate` lists your steps, and finds mistakes such as a wrong name. A step gets the same variables as `wtctl
exec`, and runs in the folder of its app.

## Add some data

This second step adds two users. `ON CONFLICT` skips those that are there already, so it does no harm when it runs
again:

```sh title=".wtctl/hooks/after-create/20-seed.sh"
#!/bin/sh
set -eu
psql "$DATABASE_URL" -X -v ON_ERROR_STOP=1 <<'SQL'
INSERT INTO users (email, name) VALUES
  ('ada@example.com', 'Ada'),
  ('grace@example.com', 'Grace')
ON CONFLICT (email) DO NOTHING;
SQL
```

The column in `ON CONFLICT` has to be unique. Without `ON_ERROR_STOP`, `psql` would report success even when a statement
fails.

## Make every step safe to run twice

> **A step can run again on a database that is in use**
>
> When a later step fails, the next `wtctl attach` starts again with the first one. When one database is created again,
> all steps of the app run, also those for its other databases. A step that empties a table first would then delete your
> work.

So a second run has to succeed, and must not change data that somebody has worked with:

- **Migrate** with a tool that remembers what it has run. Never use a command that resets the database.
- **Seed** only what is missing, as above.
- **Restore a dump** only into an empty database, and in one transaction.
- **Create** other things only after a look, or with a command such as `mkdir -p`.
- **Delete** so that it also succeeds when the thing is gone, as `rm -f` does.

Try each new step twice before you commit it:

```console
$ chmod +x .wtctl/hooks/after-create/*.sh
$ wtctl exec .wtctl/hooks/after-create/20-seed.sh
$ wtctl exec .wtctl/hooks/after-create/20-seed.sh
```

Then commit the steps. Each worktree runs those of its own branch.

## Install what the steps need

A new worktree has no `node_modules`, so `npm run migrate` would fail in it. Install them in an earlier step:

```sh title=".wtctl/hooks/after-create/05-install.sh"
#!/bin/sh
set -eu
npm install
```

Or let wtctl [copy the folder](/docs/reuse-worktrees/#copy-caches-into-new-worktrees) from your main checkout.

## Restore a dump

If your test data is large, restore a dump in place of seeding. This step comes before the migrations, because the
database is no longer empty after them:

```sh title=".wtctl/hooks/after-create/07-restore.sh"
#!/bin/sh
set -eu
tables=$(psql "$DATABASE_URL" -XAtc \
  "select count(*) from pg_tables where schemaname = 'public'")
if [ "$tables" = 0 ]; then
  pg_restore --single-transaction --no-owner \
    -d "$DATABASE_URL" "$HOME/.cache/shop/dev.dump"
fi
```

With one transaction, a restore that is cut short leaves nothing behind, and the next run starts over.

## The four hooks

- **`before-create`** runs before databases and containers are created. Write a file here that a container needs. A
  variable with the address of a new database is not set yet.
- **`after-create`** runs when they are ready. Migrate and seed here.
- **`before-destroy`** runs before `wtctl detach` removes anything. Delete what a step has made elsewhere, such as a
  storage bucket.
- **`after-destroy`** runs when the environment is gone. Delete files that a container has left.

The create hooks run until all of their steps have succeeded once, and again when a database or a Compose resource is
new, and in every new lease. A step that you add later does not run by itself in a worktree where they have already
succeeded. Run it there with `wtctl exec`.

## When a step fails

`wtctl attach` stops, and the environment stays. Correct the step, and run `wtctl attach` again. A failed
`before-destroy` step stops `wtctl detach` before it removes anything.

`--no-hooks` runs no hooks this once, such as when one of them is broken.

## Tests and several apps

A step uses the normal values of its app. For those of a [variant](/docs/tests/), call `wtctl exec` in the step. In a
repo with several apps, also name the app, even in a step in its own folder. Without the name, `wtctl exec` fails, and with
`set -e`, so does the step:

```sh title="apps/api/.wtctl/hooks/after-create/10-migrate.sh"
#!/bin/sh
set -eu
npm run migrate
wtctl exec --namespace api --variant test npm run migrate
```

## What a step knows

Besides the variables of your app, each step has these:

- **`WTCTL_HOOK`**: the name of the hook
- **`WTCTL_NEW_RESOURCES`**: in `after-create`, the resources that are new, such as `dev test`
- **`WTCTL_ENVIRONMENT`**: the ID of the environment
- **`WTCTL_WORKTREE`**: the folder of the worktree
- **`WTCTL_MAIN_CHECKOUT`**: the folder of the main checkout
- **`WTCTL_BRANCH`**: the branch, if there is one

In `after-destroy`, a step gets none of the variables of your app, because the environment is gone.
