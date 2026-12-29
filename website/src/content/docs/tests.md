---
title: Tests
description: Other values for your tests, and a second database that they can empty.
summary: Other values, and a second database
group: Guides
order: 4
---

With this guide, your tests run on a database of their own in each worktree. They can empty it without touching the data
that you work with, and the tests of two worktrees never meet.

## Add a variant

A **variant** gives other values to the same variables. This one is called `test`:

```yaml title="wtctl.yaml"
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
  LOG_LEVEL: debug
variants:
  test:
    variables:
      PORT:
        generate: port
      DATABASE_URL: ${resource.test.URL}
      LOG_LEVEL: warn
```

A variant lists only what differs, and has everything else from the app. `APP_URL` is not in the list, but it still has
the port of the tests, because `${PORT}` always means the value of the variant that you use.

> **Give the variant its own generator**
>
> A value that wtctl makes is shared, unless the variant has a generator too. Without its own `PORT`, the tests here
> would use the port of your app.

## Run your tests

Commit the change on your base branch. `wtctl attach` creates the second database, and `--variant` chooses the values:

```console
$ wtctl attach
$ wtctl exec --variant test npm run migrate
$ wtctl exec --variant test npm test
```

`wtctl env` and `wtctl shell` take `--variant` too.

## An env file for the tests

Some tools read `.env.test` on their own. Name it in the variant, and add it to `.gitignore`. wtctl replaces the whole
file, so [save your own values first](/docs/env-files/):

```yaml title="wtctl.yaml"
env_files:
  - .env
variables:
  PORT:
    generate: port
    range: web
variants:
  test:
    env_files:
      - .env.test
    variables:
      PORT:
        generate: port
```

## If your framework names the test database itself

Some frameworks add something like `_test` to the name of your database, and create that one. Point them at the database
from wtctl instead. wtctl does not delete what your framework created, so it would stay behind after `wtctl detach`.
